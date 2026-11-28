// DUMMY
use async_imap::imap_proto::parser::parse_response;

use super::*;

fn fetch(bytes: &[u8]) -> RawFetch {
    let (_, r) = parse_response(bytes).expect("parses");
    parse_fetch(&r).expect("a fetch")
}

#[test]
fn reads_flags_thread_date_and_sections() {
    let line = b"* 3 FETCH (UID 42 FLAGS (\\Seen \\Flagged) X-GM-THRID 1278455344230334865 \
INTERNALDATE \" 5-Nov-2026 10:30:00 +0100\" BODY[HEADER.FIELDS (FROM)] {14}\r\nFrom: a@b.io\r\n \
BODY[TEXT]<0> {5}\r\nhello)\r\n";
    let f = fetch(line);

    assert_eq!(f.uid, 42);
    assert!(f.seen && f.flagged && !f.draft);
    assert_eq!(f.thrid, Some(1278455344230334865));
    // 10:30 at +01:00 is 09:30 UTC.
    assert_eq!(f.internal, Some(1_793_871_000));
    assert_eq!(f.header, b"From: a@b.io\r\n");
    assert_eq!(f.text, b"hello");
    assert!(f.body.is_empty());
}

#[test]
fn unseen_messages_have_no_seen_flag() {
    let f = fetch(b"* 1 FETCH (UID 7 FLAGS ())\r\n");
    assert!(!f.seen && !f.flagged);
}

#[test]
fn other_responses_are_not_fetches() {
    let (_, r) = parse_response(b"* SEARCH 4 9 2\r\n").unwrap();
    assert!(parse_fetch(&r).is_none());
    assert_eq!(parse_search(&r), Some(vec![4, 9, 2]));
}

#[test]
fn the_envelope_is_a_fallback_for_sender_and_subject() {
    let f = fetch(b"* 1 FETCH (UID 5 ENVELOPE (NIL \"Hi\" ((\"Ann\" NIL \"ann\" \"x.io\")) NIL NIL NIL NIL NIL NIL \"<id@x>\"))\r\n");
    assert_eq!(f.env_subject.as_deref(), Some("Hi"));
    let from = f.env_from.unwrap();
    assert_eq!((from.name.as_deref(), from.email.as_str()), (Some("Ann"), "ann@x.io"));
}

#[test]
fn a_membership_answer_carries_only_uid_and_thread() {
    // NOTE: ids come from the fake generator in `fixtures`; the thread is a decimal u64 above i64::MAX.
    let f = fetch(b"* 9 FETCH (UID 31877 X-GM-THRID 18446744073709551000)\r\n");
    assert_eq!((f.uid, f.thrid), (31877, Some(18_446_744_073_709_551_000)));
    assert!(f.header.is_empty() && f.text.is_empty() && f.msgid.is_none());
}

#[test]
fn a_lite_summary_has_headers_and_no_text() {
    let line = b"* 2 FETCH (UID 8 FLAGS () X-GM-THRID 55 X-GM-MSGID 66 BODY[HEADER.FIELDS (FROM TO)] {23}\r\nFrom: ana@example.com\r\n)\r\n";
    let f = fetch(line);
    assert_eq!((f.uid, f.thrid, f.msgid), (8, Some(55), Some(66)));
    assert_eq!(f.header, b"From: ana@example.com\r\n");
    assert!(f.text.is_empty());
}
