// DUMMY
//! The body prefetch against the fake server.

use std::time::Duration;

use super::evict::{Limits, run as evict};
use super::fake_remote::{INBOX, account};
use super::prefetch::{self, Progress};
use super::sync_tests::{settle, setup, sync};
use super::{now, testing};

const NONE: Duration = Duration::ZERO;

#[tokio::test]
async fn the_newest_bodies_are_saved_and_the_count_is_a_ceiling() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 200);
    settle(&store, &remote).await;

    let done = prefetch::run(&store, remote.as_ref(), &account(), INBOX, NONE, 150).await.unwrap();
    assert_eq!(done, Progress { saved: 150, skipped: 0 });
    assert_eq!(store.bodies_count().await.unwrap(), 150);
    assert!(store.has_body(INBOX, 200, None).await.unwrap(), "the newest is there");
    assert!(!store.has_body(INBOX, 50, None).await.unwrap(), "past the ceiling nothing is fetched");
}

#[tokio::test]
async fn what_is_saved_is_not_fetched_again() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 20);
    sync(&store, &remote).await.unwrap();

    prefetch::run(&store, remote.as_ref(), &account(), INBOX, NONE, 150).await.unwrap();
    let first = remote.count(|c| c.fetch_message);
    let again = prefetch::run(&store, remote.as_ref(), &account(), INBOX, NONE, 150).await.unwrap();

    assert_eq!((first, again.saved), (20, 0));
    assert_eq!(remote.count(|c| c.fetch_message), first);
}

#[tokio::test]
async fn a_network_error_stops_it_and_the_next_run_resumes() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 10);
    sync(&store, &remote).await.unwrap();

    remote.fail_messages_after(Some(3));
    assert!(prefetch::run(&store, remote.as_ref(), &account(), INBOX, NONE, 150).await.is_err());
    assert_eq!(store.bodies_count().await.unwrap(), 3);
    assert_eq!(remote.count(|c| c.fetch_message), 4, "it did not go on after the failure");

    remote.fail_messages_after(None);
    prefetch::run(&store, remote.as_ref(), &account(), INBOX, NONE, 150).await.unwrap();
    assert_eq!(store.bodies_count().await.unwrap(), 10);
    assert_eq!(remote.count(|c| c.fetch_message), 4 + 7, "the first three were kept");
}

#[tokio::test]
async fn one_body_serves_the_whole_conversation() {
    let (_d, store, remote) = setup().await;
    let uids = remote.add(INBOX, 6);
    // The last two messages are one conversation.
    remote.with(|i| i.boxes.get_mut(INBOX).unwrap().rows.get_mut(&uids[4]).unwrap().thrid = Some(7));
    remote.with(|i| i.boxes.get_mut(INBOX).unwrap().rows.get_mut(&uids[5]).unwrap().thrid = Some(7));
    sync(&store, &remote).await.unwrap();

    let done = prefetch::run(&store, remote.as_ref(), &account(), INBOX, NONE, 150).await.unwrap();
    assert_eq!((done.saved, done.skipped), (5, 1), "the older one of the pair was not fetched");
    assert_eq!(remote.count(|c| c.fetch_message), 5);

    // Reachable from the id that was not fetched.
    let thread = store.saved_in_thread(7).await.unwrap().expect("conversation saved");
    assert_eq!(thread.summary.id, testing::id_of(INBOX, uids[5]));
}

#[tokio::test]
async fn prefetched_bodies_go_before_the_ones_the_user_read() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 3);
    sync(&store, &remote).await.unwrap();

    let read = super::fake_source::message_of(INBOX, &remote.row(INBOX, 1).unwrap());
    store.save_message(INBOX, 1, None, &read).await.unwrap();
    let own = store.bodies_size().await.unwrap();
    prefetch::run(&store, remote.as_ref(), &account(), INBOX, NONE, 150).await.unwrap();
    assert_eq!(store.bodies_count().await.unwrap(), 3);

    // Room for the opened one only: both prefetched ones are dropped, not the read one.
    let limits = Limits { body_budget: own, window_cap: 5000, window_target: 2000, idle_secs: i64::MAX / 2 };
    evict(&store, now(), limits).await.unwrap();

    assert!(store.has_body(INBOX, 1, None).await.unwrap());
    assert_eq!(store.bodies_count().await.unwrap(), 1);
}

#[tokio::test]
async fn opening_a_prefetched_message_promotes_it() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 2);
    sync(&store, &remote).await.unwrap();
    prefetch::run(&store, remote.as_ref(), &account(), INBOX, NONE, 150).await.unwrap();

    // Reading uid 2 stamps it as used; uid 1 stays "never used".
    assert!(store.saved_message(INBOX, 2).await.unwrap().is_some());
    let limits = Limits { body_budget: store.bodies_size().await.unwrap() - 1, window_cap: 5000, window_target: 2000, idle_secs: i64::MAX / 2 };
    evict(&store, now(), limits).await.unwrap();

    assert!(store.has_body(INBOX, 2, None).await.unwrap());
    assert!(!store.has_body(INBOX, 1, None).await.unwrap());
}
