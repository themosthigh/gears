// DUMMY
use super::*;
use crate::mail::imap::fixtures::{build, rng, Style};

fn parsed(b: &[u8]) -> Message<'_> {
    MessageParser::default().parse(b).expect("parses")
}

#[test]
fn plain_text_is_used_as_is() {
    let m = build(Style::Plain, &mut rng(10));
    let raw = m.raw();
    assert_eq!(plain_text(&parsed(&raw)), m.text.trim());
}

#[test]
fn decodes_transfer_encodings_and_charsets() {
    for style in [Style::QuotedPrintable, Style::Base64, Style::Latin1, Style::ShiftJis] {
        let m = build(style, &mut rng(11));
        let raw = m.raw();
        assert_eq!(plain_text(&parsed(&raw)), m.text.trim(), "{style:?}");
    }
}

#[test]
fn alternative_prefers_the_plain_part() {
    let m = build(Style::Alternative, &mut rng(12));
    let raw = m.raw();
    let text = plain_text(&parsed(&raw));
    assert_eq!(text, m.text.trim());
    assert!(!text.contains("HTML copy"));
}

#[test]
fn html_only_is_converted_to_text() {
    let m = build(Style::HtmlOnly, &mut rng(13));
    let raw = m.raw();
    let text = plain_text(&parsed(&raw));

    assert!(text.contains(m.text.split_whitespace().next().unwrap()));
    assert!(text.contains("Bye"));
    assert!(!text.contains('<') && !text.contains("margin"), "{text:?}");
}

#[test]
fn attachments_are_metadata_and_stay_out_of_the_text() {
    let m = build(Style::WithAttachment, &mut rng(14));
    let raw = m.raw();
    assert_eq!(plain_text(&parsed(&raw)), m.text.trim());

    let t = thread_message(&m.full_fetch(5), "INBOX", "me@gmail.com");
    assert_eq!(t.body, m.text.trim());
    assert_eq!((t.attachments.len(), t.attachments[0].filename.as_str()), (1, "report.pdf"));
}

#[test]
fn a_thread_message_knows_who_sent_it() {
    let m = build(Style::Plain, &mut rng(15));
    let t = thread_message(&m.full_fetch(5), "[Gmail]/All Mail", "someone@else.io");
    assert_eq!(t.id, "[Gmail]/All Mail#5");
    assert_eq!((t.from.as_str(), t.from_addr.as_str(), t.to.as_str()), (m.from.name.as_str(), m.from.addr.as_str(), m.to.addr.as_str()));
    assert!(!t.is_me);
    assert!(t.date.contains("November") && t.date.len() > 10, "{:?}", t.date);

    let mine = thread_message(&m.full_fetch(5), "INBOX", &m.from.addr.to_uppercase());
    assert!(mine.is_me);
}

#[test]
fn the_opened_message_supplies_the_body_and_flags() {
    let (a, b) = (build(Style::Plain, &mut rng(16)), build(Style::Plain, &mut rng(17)));
    let mut opened = a.full_fetch(1);
    opened.seen = true;
    opened.flagged = true;

    let thread = vec![thread_message(&a.full_fetch(1), "All", "me@x.io"), thread_message(&b.full_fetch(2), "All", "me@x.io")];
    let msg = assemble(&opened, "INBOX#9", thread, 0, "me@x.io");

    assert_eq!(msg.summary.id, "INBOX#9");
    assert_eq!(msg.body, a.text.trim());
    assert_eq!(msg.summary.thread_count, 2);
    assert!(msg.summary.starred && !msg.summary.unread);
    assert_eq!(msg.thread.len(), 2);
}
