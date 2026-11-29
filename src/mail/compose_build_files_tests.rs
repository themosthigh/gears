//! Attachments in the built message: structure, names, encoding and the size cap.

use super::*;
use crate::mail::compose_samples_tests::*;

fn sample() -> Outgoing {
    generate_sample_outgoing(&mut generate_sample_rng(3))
}

fn parts(b: &Built) -> (Vec<String>, String) {
    let text = String::from_utf8(b.raw.clone()).unwrap();
    let (head, body) = text.split_once("\r\n\r\n").expect("a header block");
    (head.split("\r\n").map(str::to_string).collect(), body.to_string())
}

fn header<'a>(lines: &'a [String], name: &str) -> Option<&'a str> {
    lines.iter().find_map(|l| l.strip_prefix(&format!("{name}: ")))
}

fn with_files(rng_seed: u64, n: usize) -> Outgoing {
    let mut rng = generate_sample_rng(rng_seed);
    let mut out = sample();
    out.html = Some("<p>Hello</p>".into());
    out.attachments = (0..n).map(|_| generate_sample_file(&mut rng)).collect();
    out
}

#[test]
fn attachments_make_a_mixed_message_with_the_alternative_part_first() {
    let out = with_files(20, 2);
    let (lines, body) = parts(&build(&out).unwrap());

    assert!(header(&lines, "Content-Type").unwrap().starts_with("multipart/mixed"));
    let alt = body.find("multipart/alternative").expect("the text part group");
    let first_file = body.find("Content-Disposition: attachment").expect("a file part");
    assert!(alt < first_file, "text and HTML come before the files");
    assert_eq!(body.matches("Content-Disposition: attachment").count(), 2);
    for f in &out.attachments {
        assert!(body.contains(&format!("filename=\"{}\"", f.name)), "{}", f.name);
    }
    // Threading and ids are untouched by the new structure.
    assert_eq!(header(&lines, "Message-ID"), Some("<gears-1-2@mail.test>"));
    // A reply with attachments (the inline composer sends them too) stays in its thread.
    assert_eq!(header(&lines, "In-Reply-To"), Some("<parent-3@mail.test>"));
    assert_eq!(header(&lines, "References"), Some("<parent-1@mail.test> <parent-3@mail.test>"));
}

#[test]
fn a_plain_message_with_a_file_is_mixed_with_a_text_part() {
    let mut out = with_files(21, 1);
    out.html = None;
    let (lines, body) = parts(&build(&out).unwrap());

    assert!(header(&lines, "Content-Type").unwrap().starts_with("multipart/mixed"));
    assert!(!body.contains("multipart/alternative"));
    assert!(body.find("text/plain").unwrap() < body.find("Content-Disposition: attachment").unwrap());
}

#[test]
fn file_bytes_are_encoded_not_pasted() {
    let mut out = with_files(22, 0);
    out.attachments = vec![OutFile { path: "x".into(), name: "p.bin".into(), mime: "application/octet-stream".into(), bytes: b"\r\nBcc: x@y.io\r\n\0".to_vec() }];
    let raw = String::from_utf8(build(&out).unwrap().raw).unwrap();

    assert!(raw.contains("Content-Transfer-Encoding: base64"));
    assert!(!raw.contains("Bcc: x@y.io"));
}

#[test]
fn hostile_file_names_cannot_break_the_header() {
    let mut out = with_files(23, 0);
    out.attachments = vec![OutFile { path: "x".into(), name: "a\"\r\nX-Evil: 1\r\n/../b.txt".into(), mime: "text/plain".into(), bytes: b"x".to_vec() }];
    let raw = String::from_utf8(build(&out).unwrap().raw).unwrap();

    assert!(!raw.contains("\r\nX-Evil"), "{raw}");
    assert!(raw.contains("filename=\"b.txt\""));
}

#[test]
fn non_ascii_names_use_rfc_2231() {
    let mut out = with_files(24, 0);
    out.attachments = vec![OutFile { path: "x".into(), name: "R\u{e9}sum\u{e9} \u{65e5}\u{672c}.pdf".into(), mime: "application/pdf".into(), bytes: b"x".to_vec() }];
    let raw = String::from_utf8(build(&out).unwrap().raw).unwrap();

    assert!(raw.contains("filename*0*=utf-8''") || raw.contains("filename*=utf-8''"), "{raw}");
    assert!(raw.is_ascii(), "the whole message stays 7-bit clean");
}

#[test]
fn a_bad_mime_falls_back_and_cannot_inject() {
    let mut out = with_files(25, 0);
    out.attachments = vec![OutFile { path: "x".into(), name: "a.bin".into(), mime: "text/plain\r\nX-Evil: 1".into(), bytes: b"x".to_vec() }];
    let raw = String::from_utf8(build(&out).unwrap().raw).unwrap();
    assert!(!raw.contains("\r\nX-Evil"));
}

#[test]
fn unread_or_oversized_attachments_are_refused() {
    let mut out = with_files(26, 1);
    out.attachments[0].bytes.clear();
    assert_eq!(build(&out).err(), Some(MailError::Invalid("an attachment was not read")));

    let mut out = with_files(27, 0);
    out.attachments = vec![OutFile { path: "x".into(), name: "big.bin".into(), mime: "application/octet-stream".into(), bytes: vec![1; 20 * 1024 * 1024] }];
    assert_eq!(build(&out).err(), Some(MailError::Invalid("the attachments are too large")));
}

#[test]
fn a_file_just_under_the_cap_still_builds() {
    let mut out = with_files(28, 0);
    let mut size = LIMIT_BYTES / 4 * 3;
    while encoded_size(size) > LIMIT_BYTES {
        size -= 1;
    }
    out.attachments = vec![OutFile { path: "x".into(), name: "edge.bin".into(), mime: "application/octet-stream".into(), bytes: vec![9; size as usize] }];
    assert!(build(&out).is_ok());
}
