// DUMMY
use super::*;
use crate::mail::imap::fixtures::{build, rng, Style};

fn first_words(text: &str, n: usize) -> String {
    text.split_whitespace().take(n).collect::<Vec<_>>().join(" ")
}

#[test]
fn reads_sender_subject_flags_and_snippet() {
    let m = build(Style::Plain, &mut rng(1));
    let mut f = m.summary_fetch(42);
    f.seen = false;
    f.flagged = true;
    f.internal = Some(1_793_000_000);

    let s = summary(&f, "INBOX");
    assert_eq!(s.id, "INBOX#42");
    assert_eq!((s.from.as_str(), s.from_addr.as_str()), (m.from.name.as_str(), m.from.addr.as_str()));
    assert_eq!(s.subject, m.subject);
    assert!(s.unread && s.starred);
    assert!(s.snippet.starts_with(&first_words(&m.text, 6)), "{:?} vs {:?}", s.snippet, m.text);
    assert!(!s.day.is_empty() && s.time.len() == 5);
    assert_eq!(s.thread_count, 1);
}

#[test]
fn decodes_every_transfer_encoding_and_charset_in_snippets() {
    for (style, tail) in [
        (Style::QuotedPrintable, "caf\u{e9}"),
        (Style::Base64, "caf\u{e9}"),
        (Style::Latin1, "caf\u{e9}"),
        (Style::ShiftJis, "\u{65e5}\u{672c}\u{8a9e}"),
    ] {
        let m = build(style, &mut rng(2));
        let s = summary(&m.summary_fetch(1), "INBOX");
        assert!(s.snippet.starts_with(&first_words(&m.text, 5)), "{style:?}: {:?}", s.snippet);
        // The tail is only inside the 400 byte prefix for short bodies.
        if m.body.len() < 400 {
            assert!(s.snippet.contains(tail), "{style:?}: {:?}", s.snippet);
        }
    }
}

#[test]
fn a_cut_off_prefix_still_gives_a_snippet() {
    for style in [Style::Base64, Style::QuotedPrintable, Style::HtmlOnly, Style::Alternative, Style::WithAttachment] {
        let m = build(style, &mut rng(3));
        let mut f = m.summary_fetch(1);
        f.text.truncate(150);
        let s = summary(&f, "INBOX");
        assert!(!s.snippet.is_empty(), "{style:?}");
        assert!(!s.snippet.contains('<'), "{style:?}: {:?}", s.snippet);
    }
}

#[test]
fn html_only_and_alternative_snippets_have_no_markup() {
    let html = build(Style::HtmlOnly, &mut rng(4));
    let s = summary(&html.summary_fetch(1), "INBOX");
    assert!(s.snippet.starts_with(&first_words(&html.text, 4)), "{:?}", s.snippet);
    assert!(!s.snippet.contains("margin"));

    let alt = build(Style::Alternative, &mut rng(5));
    let s = summary(&alt.summary_fetch(1), "INBOX");
    assert!(s.snippet.starts_with(&first_words(&alt.text, 4)));
    assert!(!s.snippet.contains("HTML copy"));
}

#[test]
fn encoded_header_words_are_decoded() {
    let mut m = build(Style::Plain, &mut rng(6));
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, format!("{} caf\u{e9}", m.subject));
    m.header = m.header.replace(&format!("Subject: {}", m.subject), &format!("Subject: =?UTF-8?B?{b64}?="));
    let s = summary(&m.summary_fetch(1), "INBOX");
    assert_eq!(s.subject, format!("{} caf\u{e9}", m.subject));
}

#[test]
fn falls_back_to_the_envelope_and_to_placeholders() {
    let f = RawFetch {
        uid: 9,
        env_subject: Some("Hello".into()),
        env_from: Some(super::super::raw::RawAddr { name: None, email: "ann@x.io".into() }),
        ..Default::default()
    };
    let s = summary(&f, "INBOX");
    assert_eq!((s.subject.as_str(), s.from.as_str(), s.from_addr.as_str()), ("Hello", "ann", "ann@x.io"));

    let blank = summary(&RawFetch { uid: 1, ..Default::default() }, "INBOX");
    assert_eq!(blank.subject, "(no subject)");
}

#[test]
fn ids_round_trip_even_with_odd_mailbox_names() {
    assert_eq!(split_id(&message_id("[Gmail]/All Mail", 7)), Some(("[Gmail]/All Mail", 7)));
    assert_eq!(split_id(&message_id("Work #1", 12)), Some(("Work #1", 12)));
    assert_eq!(split_id("nope"), None);
    assert_eq!(split_id("INBOX#x"), None);
    assert_eq!(split_id("INBOX#0"), None);
}

#[test]
fn participants_are_first_names_with_me() {
    let who = vec![
        ("Ana Silva".to_string(), "ana@x.io".to_string()),
        ("Bob".to_string(), "ME@gmail.com".to_string()),
        ("Ana Silva".to_string(), "ana@x.io".to_string()),
    ];
    assert_eq!(participants(&who, "me@gmail.com"), "Ana, me");
}

#[test]
fn a_lite_row_has_no_snippet_and_the_snippet_fetch_supplies_it() {
    let m = build(Style::QuotedPrintable, &mut rng(8));
    let full = m.summary_fetch(5);

    // The lite answer carries the headers only.
    let lite = RawFetch { text: Vec::new(), ..full.clone() };
    let s = summary(&lite, "INBOX");
    assert_eq!((s.subject.as_str(), s.snippet.as_str()), (m.subject.as_str(), ""));

    // The snippet answer decodes the prefix with the headers it asked for.
    let late = snippet_of(&full);
    assert_eq!(late, summary(&full, "INBOX").snippet);
    assert!(late.starts_with(&first_words(&m.text, 4)));
}
