use super::*;
use crate::mail::compose_samples_tests::*;

fn sample() -> Outgoing {
    generate_sample_outgoing(&mut generate_sample_rng(3))
}

/// Header lines (unfolded names only) and body of built bytes.
fn parts(b: &Built) -> (Vec<String>, String) {
    let text = String::from_utf8(b.raw.clone()).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").expect("a header block");
    (head.split("\r\n").map(str::to_string).collect(), body.to_string())
}

fn header<'a>(lines: &'a [String], name: &str) -> Option<&'a str> {
    lines.iter().find_map(|l| l.strip_prefix(&format!("{name}: ")))
}

#[test]
fn a_reply_carries_its_threading_headers() {
    let out = sample();
    let (lines, body) = parts(&build(&out).unwrap());

    assert_eq!(header(&lines, "Message-ID"), Some("<gears-1-2@mail.test>"));
    assert_eq!(header(&lines, "In-Reply-To"), Some("<parent-3@mail.test>"));
    assert_eq!(header(&lines, "References"), Some("<parent-1@mail.test> <parent-3@mail.test>"));
    assert_eq!(header(&lines, "Subject"), Some(out.subject.as_str()));
    assert!(header(&lines, "Date").is_some());
    assert!(header(&lines, "Content-Type").unwrap().starts_with("text/plain"));
    assert!(body.contains(out.body.split_whitespace().next().unwrap()));
}

#[test]
fn bcc_is_in_the_envelope_only() {
    let out = sample();
    let built = build(&out).unwrap();
    let raw = String::from_utf8(built.raw.clone()).unwrap();

    assert!(!raw.contains(&out.bcc[0]) && !raw.to_lowercase().contains("\r\nbcc:"));
    let rcpts: Vec<String> = built.envelope.to().iter().map(|a| a.to_string()).collect();
    assert_eq!(rcpts, [out.to[0].clone(), out.cc[0].clone(), out.bcc[0].clone()]);
    assert_eq!(built.envelope.from().unwrap().to_string(), out.from);
}

#[test]
fn line_breaks_cannot_start_new_headers() {
    let mut rng = generate_sample_rng(4);
    let evil = generate_sample_addrs(&mut rng, 1).remove(0);
    let mut out = sample();
    out.subject = format!("Hi\r\nBcc: {evil}\r\nX-Evil: 1");
    out.in_reply_to = Some(format!("p@mail.test>\r\nX-Evil: 2\r\nX-Pad: <x"));
    out.references = vec![format!("a@mail.test\nX-Evil: 3")];
    out.message_id = format!("id@mail.test\r\nX-Evil: 4");

    let built = build(&out).unwrap();
    let (lines, _) = parts(&built);
    let names: Vec<&str> = lines.iter().filter(|l| !l.starts_with([' ', '\t'])).filter_map(|l| l.split(':').next()).collect();

    for bad in ["Bcc", "X-Evil", "X-Pad"] {
        assert!(!names.contains(&bad), "{bad} was injected: {names:?}");
    }
    assert_eq!(names.iter().filter(|n| **n == "Subject").count(), 1);
    // The break is gone, so the rest is inert text inside the one Subject value.
    assert!(header(&lines, "Subject").unwrap().starts_with("HiBcc: "));
    assert_eq!(header(&lines, "Message-ID"), Some("<id@mail.testX-Evil:4>"));
}

#[test]
fn an_address_with_a_line_break_is_refused_not_split() {
    let mut out = sample();
    let evil = generate_sample_addrs(&mut generate_sample_rng(5), 1).remove(0);
    out.to = vec![format!("{}\r\nBcc: {evil}", out.to[0])];
    assert!(matches!(build(&out), Err(MailError::Invalid(_))));
}

#[test]
fn nothing_is_sent_without_a_recipient_an_id_or_a_valid_address() {
    let mut out = sample();
    out.to.clear();
    out.cc.clear();
    out.bcc.clear();
    assert_eq!(build(&out).err(), Some(MailError::Invalid("there is nobody to send it to")));

    let mut out = sample();
    out.message_id = " <> ".into();
    assert!(matches!(build(&out), Err(MailError::Invalid(_))));

    let mut out = sample();
    out.from = "not an address".into();
    assert!(matches!(build(&out), Err(MailError::Invalid(_))));
}

#[test]
fn a_new_message_without_a_parent_has_no_threading_headers() {
    let mut out = sample();
    out.in_reply_to = None;
    out.references.clear();
    let (lines, _) = parts(&build(&out).unwrap());
    assert!(header(&lines, "In-Reply-To").is_none() && header(&lines, "References").is_none());
}

#[test]
fn html_makes_a_multipart_alternative_with_text_first() {
    let mut out = sample();
    out.html = Some("<p>Hello <b>there</b></p>".into());
    let (lines, body) = parts(&build(&out).unwrap());

    assert!(header(&lines, "Content-Type").unwrap().starts_with("multipart/alternative"));
    let (plain, html) = (body.find("text/plain").expect("a text part"), body.find("text/html").expect("an html part"));
    assert!(plain < html, "the text part must come before the HTML part");
    assert!(body.contains("Hello <b>there</b>") || body.contains("Hello =3Cb"));
    // Threading headers are the same as in the plain-only path.
    assert_eq!(header(&lines, "In-Reply-To"), Some("<parent-3@mail.test>"));
    assert_eq!(header(&lines, "Message-ID"), Some("<gears-1-2@mail.test>"));
}

#[test]
fn a_blank_html_body_falls_back_to_plain_text_only() {
    let mut out = sample();
    out.html = Some("  \n ".into());
    let (lines, _) = parts(&build(&out).unwrap());
    assert!(header(&lines, "Content-Type").unwrap().starts_with("text/plain"));
}

#[test]
fn html_cannot_inject_headers_or_bcc() {
    let evil = generate_sample_addrs(&mut generate_sample_rng(6), 1).remove(0);
    let mut out = sample();
    out.html = Some(format!("<p>x</p>\r\nBcc: {evil}\r\n\r\n--boundary\r\nX-Evil: 1"));
    let built = build(&out).unwrap();
    let (lines, _) = parts(&built);

    let names: Vec<&str> = lines.iter().filter(|l| !l.starts_with([' ', '\t'])).filter_map(|l| l.split(':').next()).collect();
    assert!(!names.contains(&"Bcc") && !names.contains(&"X-Evil"), "{names:?}");
    assert!(built.envelope.to().iter().all(|a| a.to_string() != evil));
}
