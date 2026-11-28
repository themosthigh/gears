// DUMMY
//! Local thread counts, the membership index and the late snippets.

use std::time::Duration;

use super::fake_remote::{ALL, INBOX, account};
use super::sync_tests::{settle, setup, sync};
use super::threads_local::{Sender, local_thread};
use super::{background, index, snippets};

/// Gmail id of the conversation a UID belongs to in `add_threaded(.., 3)`.
fn thrid_of(uid: u32) -> i64 {
    i64::from(uid / 3 + 1_000)
}

#[test]
fn a_thread_counts_distinct_messages_and_names_everyone_once() {
    let s = |msgid: Option<i64>, uid: u32, name: &str, addr: &str| Sender { msgid, key: (INBOX.into(), uid), name: name.into(), addr: addr.into() };
    let senders = vec![
        s(Some(1), 1, "Ana Pop", "ana@example.com"),
        s(Some(2), 2, "Me Myself", "me@example.com"),
        s(Some(2), 9, "Me Myself", "me@example.com"),
        s(Some(3), 3, "Ana Pop", "ana@example.com"),
    ];
    let t = local_thread(7, &senders, None, "me@example.com", 5);
    assert_eq!((t.count, t.participants.as_str(), t.exact), (3, "Ana, me", false), "the copy under a second label counts once");

    let exact = local_thread(7, &senders, Some(8), "me@example.com", 5);
    assert_eq!((exact.count, exact.exact), (8, true));
    let lone = local_thread(8, &senders[..1], None, "me@example.com", 5);
    assert_eq!((lone.count, lone.participants.as_str()), (1, ""));
}

#[tokio::test]
async fn the_sync_never_searches_threads_and_the_index_makes_the_counts_exact() {
    let (_d, store, remote) = setup().await;
    remote.add_threaded(INBOX, 30, 3);
    remote.add_threaded(ALL, 30, 3);
    // Only one message of the conversation 27..29 is left in the inbox.
    remote.expunge(INBOX, &[27, 28]);
    settle(&store, &remote).await;

    assert_eq!(remote.cost().thread_searches, 0);
    let before = store.threads(&[thrid_of(29)]).await.unwrap()[&thrid_of(29)].clone();
    assert_eq!((before.count, before.exact), (1, false), "only what is cached");

    index::run(&store, remote.as_ref(), &account()).await.unwrap();
    let after = store.threads(&[thrid_of(29)]).await.unwrap()[&thrid_of(29)].clone();
    assert_eq!((after.count, after.exact), (3, true));
    assert!(!after.participants.is_empty());
}

#[tokio::test]
async fn the_index_grows_from_next_and_a_second_run_costs_one_examine() {
    let (_d, store, remote) = setup().await;
    remote.add_threaded(ALL, 12_000, 3);
    index::run(&store, remote.as_ref(), &account()).await.unwrap();

    let idx = store.member_index(ALL).await.unwrap().unwrap();
    assert_eq!((idx.floor, idx.next), (1, 12_001));
    assert_eq!(store.member_uids(ALL).await.unwrap().len(), 12_000);
    assert_eq!(remote.count(|c| c.members), 3, "5000 UIDs per command");

    let (cost, calls) = (remote.cost(), remote.count(|c| c.members));
    index::run(&store, remote.as_ref(), &account()).await.unwrap();
    assert_eq!(remote.count(|c| c.members), calls, "nothing new: no index command");
    assert_eq!(remote.cost().since(cost).commands, 1, "only the examine");

    // Only the new UIDs are fetched.
    remote.add_threaded(ALL, 10, 3);
    index::run(&store, remote.as_ref(), &account()).await.unwrap();
    assert_eq!(remote.count(|c| c.members), calls + 1);
    assert_eq!(store.member_uids(ALL).await.unwrap().len(), 12_010);
}

#[tokio::test]
async fn a_new_uidvalidity_restarts_the_index() {
    let (_d, store, remote) = setup().await;
    remote.add_threaded(ALL, 40, 3);
    index::run(&store, remote.as_ref(), &account()).await.unwrap();

    remote.bump_validity(ALL, 7);
    index::run(&store, remote.as_ref(), &account()).await.unwrap();
    let idx = store.member_index(ALL).await.unwrap().unwrap();
    assert_eq!((idx.uid_validity, idx.floor, idx.next), (2, 1, 8));
    assert_eq!(store.member_uids(ALL).await.unwrap().len(), 7, "the old UIDs are gone");
}

#[tokio::test]
async fn expunged_messages_leave_the_index_through_a_uid_set_comparison() {
    let (_d, store, remote) = setup().await;
    remote.add_threaded(ALL, 60, 3);
    index::run(&store, remote.as_ref(), &account()).await.unwrap();

    remote.expunge(ALL, &[5, 6, 59]);
    // A comparison within a minute of the last one is skipped; pretend it was long ago.
    let mut idx = store.member_index(ALL).await.unwrap().unwrap();
    idx.reconciled_at -= 3_600;
    store.save_member_index(&idx).await.unwrap();

    index::run(&store, remote.as_ref(), &account()).await.unwrap();
    let mut have = store.member_uids(ALL).await.unwrap();
    have.sort_unstable();
    let mut want = remote.uids(ALL);
    want.sort_unstable();
    assert_eq!(have, want);
}

#[tokio::test]
async fn snippets_arrive_later_for_the_rows_the_backfill_listed_without_one() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 400);
    settle(&store, &remote).await;

    // Head rows (301..=400) came whole, the backfill's without a snippet.
    let empty = store.lacking_snippets(INBOX, 1).await.unwrap();
    assert_eq!((empty.len(), empty[0]), (300, 300));

    let saved = snippets::run(&store, remote.as_ref(), &account(), INBOX).await.unwrap();
    assert_eq!(saved, 300);
    assert!(store.lacking_snippets(INBOX, 1).await.unwrap().is_empty());
}

#[tokio::test]
async fn the_background_runs_window_index_snippets_then_the_newest_bodies() {
    let (_d, store, remote) = setup().await;
    // One message per conversation: a body fetch covers its whole conversation, so threads would blur the count.
    remote.add(INBOX, 250);
    remote.add(ALL, 250);
    sync(&store, &remote).await.unwrap();
    assert_eq!(remote.count(|c| c.fetch_message), 0, "no body before the window is done");

    background::run(&store, remote.as_ref(), &account(), INBOX, Duration::ZERO).await.unwrap();
    assert!(store.state(INBOX).await.unwrap().unwrap().complete);
    assert!(store.member_index(ALL).await.unwrap().is_some_and(|i| i.floor == 1));
    assert!(store.lacking_snippets(INBOX, 1).await.unwrap().is_empty());
    assert_eq!(remote.count(|c| c.fetch_message), 150, "50 first, then up to 150 when idle");
}
