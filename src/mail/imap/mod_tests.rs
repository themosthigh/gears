//! Only what needs no network: the source's promises about writing.

use super::*;
use crate::mail::compose_samples_tests::*;
use crate::mail::smtp_fakes::rig;

fn acct() -> Account {
    Account { email: "me@gmail.com".into(), name: None }
}

#[tokio::test]
async fn flags_moves_and_sending_are_writable_so_far() {
    let src = ImapSource::new();
    assert_eq!(src.capabilities(), Caps { flags: true, move_: true, send: true, drafts: false });
    assert!(!src.read_only(), "derived from the capabilities");

    // NOTE: planning moves needs the account's folder map, so it is tested
    // through the fake wire in `write/` instead of here.
    let send = src.send(&acct(), "INBOX#1", "hi").await.unwrap_err();
    assert!(MailError::is_read_only(&send));
}

#[tokio::test]
async fn without_a_transport_sending_is_off_and_unsupported() {
    let src = ImapSource::with_mailer(None);
    assert!(!src.capabilities().send);

    let out = generate_sample_outgoing(&mut generate_sample_rng(20));
    let err = src.send_message(&acct(), out).await.unwrap_err();
    assert_eq!(MailError::of(&err), Some(&MailError::Unsupported));
}

#[tokio::test]
async fn sending_uses_smtp_only_and_never_touches_sent_over_imap() {
    let (mailer, wire, _) = rig(vec![Ok(())], false);
    let src = ImapSource::with_mailer(Some(mailer));
    let out = generate_sample_outgoing(&mut generate_sample_rng(21));

    // NOTE: this source has no IMAP credentials or network here; if the call
    // opened a session (to APPEND to Sent, say) it could not succeed.
    let shown = src.send_message(&acct(), out.clone()).await.unwrap();

    assert_eq!(wire.seen.lock().unwrap().len(), 1, "one SMTP delivery");
    assert!(shown.is_me && shown.rfc_id.as_deref() == Some(out.message_id.as_str()));
    assert_eq!(shown.body, out.body.trim());
}

#[tokio::test]
async fn a_failed_send_returns_the_error_and_no_message() {
    let (mailer, _, _) = rig(vec![Err(MailError::Network("down".into()))], false);
    let src = ImapSource::with_mailer(Some(mailer));
    let out = generate_sample_outgoing(&mut generate_sample_rng(22));

    let err = src.send_message(&acct(), out).await.unwrap_err();
    assert_eq!(MailError::of(&err), Some(&MailError::Network("down".into())));
}

#[test]
fn filters_run_on_the_server() {
    assert!(ImapSource::new().server_side_filters());
}
