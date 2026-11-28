use super::*;
use crate::mail::imap::body::thread_message;
use crate::mail::imap::fixtures::{build, rng, Style};

fn parsed(b: &[u8]) -> Message<'_> {
    MessageParser::default().parse(b).expect("parses")
}

#[test]
fn plain_text_has_no_html() {
    let m = build(Style::Plain, &mut rng(30));
    let raw = m.raw();
    assert_eq!(html_body(&parsed(&raw)), None);
    assert!(attachments(&parsed(&raw)).is_empty());
}

#[test]
fn html_only_keeps_the_markup() {
    let m = build(Style::HtmlOnly, &mut rng(31));
    let raw = m.raw();
    let html = html_body(&parsed(&raw)).expect("has html");
    assert!(html.contains('<'), "{html:?}");
}

#[test]
fn alternative_exposes_the_html_copy() {
    let m = build(Style::Alternative, &mut rng(32));
    let raw = m.raw();
    let html = html_body(&parsed(&raw)).expect("has html");
    assert!(html.contains("HTML copy"), "{html:?}");
}

#[test]
fn attachments_carry_name_mime_and_size() {
    let m = build(Style::WithAttachment, &mut rng(33));
    let raw = m.raw();
    let list = attachments(&parsed(&raw));

    assert_eq!(list.len(), 1);
    assert_eq!((list[0].filename.as_str(), list[0].mime.as_str(), list[0].size), ("report.pdf", "application/pdf", 3000));
    assert!(!list[0].inline && list[0].content_id.is_none());
}

#[test]
fn inline_images_are_told_apart_from_downloads() {
    let m = build(Style::Rich, &mut rng(34));
    let raw = m.raw();
    let msg = parsed(&raw);
    let list = attachments(&msg);

    let inline: Vec<_> = list.iter().filter(|a| a.inline).collect();
    let files: Vec<_> = list.iter().filter(|a| !a.inline).collect();
    assert_eq!(inline.len(), 1, "{list:?}");
    assert_eq!(inline[0].content_id.as_deref(), Some("logo@gears"));
    assert_eq!(inline[0].mime, "image/png");
    assert_eq!(files.len(), 1, "{list:?}");
    assert_eq!(files[0].filename, "report.pdf");

    let html = html_body(&msg).expect("has html");
    assert!(html.contains("cid:logo@gears"));
}

#[test]
fn part_bytes_returns_the_decoded_part() {
    let m = build(Style::Rich, &mut rng(35));
    let raw = m.raw();
    let list = attachments(&parsed(&raw));
    let pdf = list.iter().find(|a| a.filename == "report.pdf").expect("pdf");
    let png = list.iter().find(|a| a.inline).expect("png");

    assert_eq!(part_bytes(&raw, &pdf.id), Some(vec![7u8; 3000]));
    assert_eq!(part_bytes(&raw, &png.id), Some(vec![1u8; 120]));
}

#[test]
fn part_bytes_refuses_bodies_and_bad_ids() {
    let m = build(Style::Rich, &mut rng(36));
    let raw = m.raw();
    assert_eq!(part_bytes(&raw, "x"), None);
    assert_eq!(part_bytes(&raw, "9999"), None);
    // NOTE: part 0 is the multipart root, never a downloadable file.
    assert_eq!(part_bytes(&raw, "0"), None);
}

#[test]
fn thread_messages_carry_html_and_attachments() {
    let m = build(Style::Rich, &mut rng(37));
    let t = thread_message(&m.full_fetch(7), "INBOX", "me@gmail.com");

    assert!(t.html.as_deref().is_some_and(|h| h.contains("cid:logo@gears")));
    assert_eq!(t.attachments.len(), 2);
    // The plain-text fallback no longer repeats the attachment list.
    assert_eq!(t.body, m.text.trim());
}

#[test]
fn sizes_are_human_readable() {
    let at = |size| Attachment { size, ..Default::default() }.size_label();
    assert_eq!(at(12), "12 B");
    assert_eq!(at(2048), "2 KB");
    assert_eq!(at(3 * 1_048_576), "3.0 MB");
}

#[test]
fn old_cache_rows_without_the_new_fields_still_load() {
    let json = r#"{"id":"a","from":"A","from_addr":"a@x.io","to":"b","date":"d","body":"hi","is_me":false}"#;
    let t: crate::mail::ThreadMessage = serde_json::from_str(json).expect("deserializes");
    assert_eq!((t.html, t.attachments.len()), (None, 0));
}
