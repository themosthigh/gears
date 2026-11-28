// DUMMY
//! Only what needs no network: the source's promises about writing.

use super::*;

fn acct() -> Account {
    Account { email: "me@gmail.com".into(), name: None }
}

#[tokio::test]
async fn writing_is_refused_with_a_typed_error() {
    let src = ImapSource::new();
    assert!(src.read_only());

    let apply = src.apply(&acct(), &["INBOX#1".into()], &BulkAction::Trash).await.unwrap_err();
    assert!(MailError::is_read_only(&apply));
    assert_eq!(apply.to_string(), "Gears is read-only for now");

    let send = src.send(&acct(), "INBOX#1", "hi").await.unwrap_err();
    assert!(MailError::is_read_only(&send));
}

#[test]
fn filters_run_on_the_server() {
    assert!(ImapSource::new().server_side_filters());
}
