use super::fakes::rig;
use super::*;
use crate::mail::compose_samples_tests::*;

fn acct(out: &Outgoing) -> Account {
    Account { email: out.from.clone(), name: None }
}

#[tokio::test]
async fn a_delivery_reports_the_message_id() {
    let out = generate_sample_outgoing(&mut generate_sample_rng(10));
    let (mailer, wire, _) = rig(vec![Ok(())], false);

    let sent = mailer.send(&acct(&out), &out).await.unwrap();
    assert_eq!(sent, Sent { message_id: out.message_id.clone() });
    assert_eq!(wire.seen.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn an_expired_token_is_replaced_and_the_delivery_retried_once() {
    let out = generate_sample_outgoing(&mut generate_sample_rng(11));
    let (mailer, wire, tokens) = rig(vec![Err(MailError::AuthExpired), Ok(())], false);

    mailer.send(&acct(&out), &out).await.unwrap();

    let seen = wire.seen.lock().unwrap();
    assert_eq!(seen.iter().map(|s| s.0.as_str()).collect::<Vec<_>>(), ["token-1", "token-2"]);
    assert_eq!(seen[0].1, seen[1].1, "the retry is the same message, same Message-ID");
    assert_eq!(*tokens.issued.lock().unwrap(), 2);
}

#[tokio::test]
async fn a_second_refusal_is_final() {
    let out = generate_sample_outgoing(&mut generate_sample_rng(12));
    let (mailer, wire, _) = rig(vec![Err(MailError::AuthExpired), Err(MailError::AuthExpired), Ok(())], false);

    assert_eq!(mailer.send(&acct(&out), &out).await.unwrap_err(), MailError::AuthExpired);
    assert_eq!(wire.seen.lock().unwrap().len(), 2, "one retry, never more");
}

#[tokio::test]
async fn other_failures_are_not_retried() {
    let out = generate_sample_outgoing(&mut generate_sample_rng(13));
    let down = MailError::Network("down".into());
    let (mailer, wire, tokens) = rig(vec![Err(down.clone()), Ok(())], false);

    assert_eq!(mailer.send(&acct(&out), &out).await.unwrap_err(), down);
    assert_eq!(wire.seen.lock().unwrap().len(), 1);
    assert_eq!(*tokens.issued.lock().unwrap(), 1);
}

#[tokio::test]
async fn nothing_goes_out_for_a_bad_message_or_a_missing_token() {
    let mut out = generate_sample_outgoing(&mut generate_sample_rng(14));
    let (mailer, wire, tokens) = rig(vec![Ok(())], false);
    out.to.clear();
    out.cc.clear();
    out.bcc.clear();
    assert!(matches!(mailer.send(&acct(&out), &out).await, Err(MailError::Invalid(_))));
    assert_eq!(*tokens.issued.lock().unwrap(), 0, "no token is fetched for a message that cannot be built");

    let out = generate_sample_outgoing(&mut generate_sample_rng(14));
    let (mailer, wire2, _) = rig(vec![Ok(())], true);
    assert_eq!(mailer.send(&acct(&out), &out).await.unwrap_err(), MailError::AuthExpired);
    assert!(wire.seen.lock().unwrap().is_empty() && wire2.seen.lock().unwrap().is_empty());
}

#[tokio::test]
async fn attachments_are_read_at_send_time_and_delivered_once_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("note.txt");
    std::fs::write(&path, b"attached words").unwrap();
    let mut out = generate_sample_outgoing(&mut generate_sample_rng(15));
    out.attachments = vec![crate::mail::OutFile { path: path.clone(), name: "note.txt".into(), mime: "text/plain".into(), bytes: vec![] }];
    let (mailer, wire, _) = rig(vec![Err(MailError::AuthExpired), Ok(())], false);

    mailer.send(&acct(&out), &out).await.unwrap();

    let seen = wire.seen.lock().unwrap();
    let raw = String::from_utf8(seen[0].1.clone()).unwrap();
    assert!(raw.contains("multipart/mixed") && raw.contains("filename=\"note.txt\""));
    assert_eq!(seen[0].1, seen[1].1, "the retry resends the bytes read the first time");
    assert!(out.attachments[0].bytes.is_empty(), "the caller's message stays as it was");
}

#[tokio::test]
async fn a_vanished_attachment_stops_the_send_before_any_token_or_delivery() {
    let dir = tempfile::tempdir().unwrap();
    let mut out = generate_sample_outgoing(&mut generate_sample_rng(16));
    out.attachments = vec![crate::mail::OutFile { path: dir.path().join("gone"), name: "gone".into(), mime: "text/plain".into(), bytes: vec![] }];
    let (mailer, wire, tokens) = rig(vec![Ok(())], false);

    assert!(matches!(mailer.send(&acct(&out), &out).await, Err(MailError::Invalid(_))));
    assert_eq!(*tokens.issued.lock().unwrap(), 0);
    assert!(wire.seen.lock().unwrap().is_empty());
}
