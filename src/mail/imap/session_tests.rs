// DUMMY
use super::*;

#[test]
fn every_fetch_template_is_peek_only() {
    for items in [FetchItems::Summary, FetchItems::Full, FetchItems::Senders, FetchItems::Ids] {
        assert!(is_peek_only(items.items()), "{items:?} could mark mail as read");
    }
}

#[test]
fn the_peek_check_rejects_flag_setting_items() {
    assert!(!is_peek_only("(BODY[])"));
    assert!(!is_peek_only("(BODY.PEEK[] BODY[TEXT])"));
    assert!(!is_peek_only("(RFC822)"));
    assert!(!is_peek_only("(RFC822.TEXT)"));
    assert!(!is_peek_only("(body[])"));
    assert!(is_peek_only("(FLAGS BODY.PEEK[HEADER])"));
}

#[test]
fn builds_a_uid_set() {
    assert_eq!(fetch_command(&[9, 4, 2], FetchItems::Full), "UID FETCH 9,4,2 (UID FLAGS INTERNALDATE X-GM-THRID X-GM-MSGID BODY.PEEK[])");
}

#[test]
fn reads_special_use_flags() {
    use std::borrow::Cow;
    assert_eq!(special_of(&[NameAttribute::NoInferiors, NameAttribute::Sent]), Special::Sent);
    assert_eq!(special_of(&[NameAttribute::Extension(Cow::Borrowed("\\Important"))]), Special::Important);
    assert_eq!(special_of(&[]), Special::None);
}
