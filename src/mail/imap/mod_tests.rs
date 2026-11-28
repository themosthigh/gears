// DUMMY
//! Only what needs no network: the source's promises about writing.

use super::*;

fn acct() -> Account {
    Account { email: "me@gmail.com".into(), name: None }
}

#[tokio::test]
async fn flags_and_moves_are_writable_so_far() {
    let src = ImapSource::new();
    assert_eq!(src.capabilities(), Caps { flags: true, move_: true, send: false, drafts: false });
    assert!(!src.read_only(), "derived from the capabilities");

    // NOTE: planning moves needs the account's folder map, so it is tested
    // through the fake wire in `write/` instead of here.
    let send = src.send(&acct(), "INBOX#1", "hi").await.unwrap_err();
    assert!(MailError::is_read_only(&send));
}

#[test]
fn filters_run_on_the_server() {
    assert!(ImapSource::new().server_side_filters());
}
