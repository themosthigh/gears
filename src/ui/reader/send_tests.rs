use super::*;
use crate::mail::compose_samples_tests::*;

#[test]
fn a_retry_of_the_same_reply_keeps_its_message_id() {
    let mut rng = generate_sample_rng(40);
    let a = generate_sample_addrs(&mut rng, 1).remove(0);
    let mut slot = None;

    let print = fingerprint(&a, "INBOX#1", ReplyKind::Reply, "hello");
    let first = stable_id(&mut slot, print, || "one@mail.test".into());
    let retry = stable_id(&mut slot, print, || "two@mail.test".into());
    assert_eq!((first.as_str(), retry.as_str()), ("one@mail.test", "one@mail.test"));
}

#[test]
fn an_edited_reply_is_a_new_message() {
    let mut slot = None;
    let ids: Vec<String> = [("hello", ReplyKind::Reply), ("hello!", ReplyKind::Reply), ("hello!", ReplyKind::ReplyAll)]
        .iter()
        .enumerate()
        .map(|(n, (text, kind))| stable_id(&mut slot, fingerprint("me@x.io", "INBOX#1", *kind, text), || format!("id{n}@mail.test")))
        .collect();
    assert_eq!(ids, ["id0@mail.test", "id1@mail.test", "id2@mail.test"]);
}

#[test]
fn the_fingerprint_tells_threads_and_accounts_apart() {
    let base = fingerprint("me@x.io", "INBOX#1", ReplyKind::Reply, "hi");
    assert_eq!(base, fingerprint("me@x.io", "INBOX#1", ReplyKind::Reply, "hi"));
    assert_ne!(base, fingerprint("me@x.io", "INBOX#2", ReplyKind::Reply, "hi"));
    assert_ne!(base, fingerprint("you@x.io", "INBOX#1", ReplyKind::Reply, "hi"));
}
