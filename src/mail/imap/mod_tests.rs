// DUMMY
//! Only what needs no network: the source's promises about writing.

use super::*;

fn acct() -> Account {
    Account { email: "me@gmail.com".into(), name: None }
}

#[tokio::test]
async fn only_flags_are_writable_so_far() {
    let src = ImapSource::new();
    assert_eq!(src.capabilities(), Caps { flags: true, move_: false, send: false, drafts: false });
    assert!(!src.read_only(), "derived from the capabilities");

    // Planning fails before any connection is opened.
    for action in [BulkAction::Trash, BulkAction::Archive, BulkAction::MoveTo("sent".into())] {
        let err = src.apply(&acct(), &["INBOX#1".into()], &action).await.unwrap_err();
        assert_eq!(MailError::of(&err), Some(&MailError::Unsupported));
    }

    let send = src.send(&acct(), "INBOX#1", "hi").await.unwrap_err();
    assert!(MailError::is_read_only(&send));
}

#[test]
fn filters_run_on_the_server() {
    assert!(ImapSource::new().server_side_filters());
}
