// DUMMY
//! `light_sync` and the backfill against the fake server.

use std::sync::Arc;
use std::time::Duration;

use fake::Fake;
use fake::faker::internet::en::SafeEmail;

use super::fake_remote::{FakeRemote, INBOX, account};
use super::sync::{Freshness, light_sync};
use super::{Store, backfill, paths};

pub(super) async fn setup() -> (tempfile::TempDir, Arc<Store>, Arc<FakeRemote>) {
    let dir = tempfile::tempdir().unwrap();
    let email: String = SafeEmail().fake();
    let store = Store::open(&paths::db_path(dir.path(), &email), &email).await.unwrap();
    (dir, Arc::new(store), FakeRemote::new())
}

/// Lets the next sync run even though one just finished.
async fn forget(store: &Store, mailbox: &str) {
    store.locks.slot(mailbox).lock().await.finished = None;
}

pub(super) async fn sync(store: &Store, remote: &FakeRemote) -> anyhow::Result<()> {
    forget(store, INBOX).await;
    light_sync(store, remote, &account(), INBOX, Freshness::Refresh).await
}

/// A first sync and everything the background does for the window after it.
pub(super) async fn settle(store: &Store, remote: &FakeRemote) {
    sync(store, remote).await.unwrap();
    backfill::run(store, remote, &account(), INBOX, Duration::ZERO).await.unwrap();
}

/// The window invariant: the cache holds exactly the server UIDs in `[floor, next)`.
pub(super) async fn assert_window(store: &Store, remote: &FakeRemote) {
    let st = store.state(INBOX).await.unwrap().expect("state");
    let mut want: Vec<u32> = remote.uids(INBOX).into_iter().filter(|u| *u >= st.floor_uid && *u < st.uid_next).collect();
    let mut have = store.uids_from(INBOX, st.floor_uid).await.unwrap();
    want.sort_unstable();
    have.sort_unstable();
    assert_eq!(have, want, "window [{}, {}) is not exact", st.floor_uid, st.uid_next);
}

#[tokio::test]
async fn the_first_sync_fetches_only_the_head_and_the_backfill_completes_a_small_mailbox() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 250);
    sync(&store, &remote).await.unwrap();

    // The first sync reports itself done after the newest 100 messages.
    let st = store.state(INBOX).await.unwrap().unwrap();
    assert_eq!((st.floor_uid, st.uid_next, st.complete, st.exists_count), (151, 251, false, 250));
    assert!(st.synced_at > 0, "synced_at is written after the head chunk");
    assert_eq!(remote.count(|c| c.fetch_rows), 1);
    assert_window(&store, &remote).await;

    backfill::run(&store, remote.as_ref(), &account(), INBOX, Duration::ZERO).await.unwrap();
    let st = store.state(INBOX).await.unwrap().unwrap();
    assert_eq!((st.floor_uid, st.complete), (1, true));
    assert_eq!(st.unseen, Some(250), "the unread count comes with the backfill");
    assert_window(&store, &remote).await;
}

#[tokio::test]
async fn a_big_mailbox_starts_with_its_newest_hundred() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 1500);
    sync(&store, &remote).await.unwrap();

    let st = store.state(INBOX).await.unwrap().unwrap();
    assert_eq!((st.floor_uid, st.complete), (1401, false));
    assert_eq!(store.count_from(INBOX, 0).await.unwrap(), 100);
    assert_window(&store, &remote).await;
}

#[tokio::test]
async fn new_mail_joins_the_window_and_nothing_new_fetches_nothing() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 40);
    sync(&store, &remote).await.unwrap();

    // `UID 41:*` answers with 40 (the quirk): it must not be fetched again.
    let before = remote.count(|c| c.fetch_rows);
    sync(&store, &remote).await.unwrap();
    assert_eq!(remote.count(|c| c.fetch_rows), before);

    remote.add(INBOX, 3);
    sync(&store, &remote).await.unwrap();
    let st = store.state(INBOX).await.unwrap().unwrap();
    assert_eq!((st.floor_uid, st.uid_next), (1, 44));
    assert_eq!(store.count_from(INBOX, 0).await.unwrap(), 43);
    assert_window(&store, &remote).await;
}

#[tokio::test]
async fn expunged_and_moved_messages_disappear() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 30);
    sync(&store, &remote).await.unwrap();

    remote.expunge(INBOX, &[3, 10, 29]);
    sync(&store, &remote).await.unwrap();

    assert_eq!(store.count_from(INBOX, 0).await.unwrap(), 27);
    assert!(!store.uids_from(INBOX, 0).await.unwrap().contains(&10));
    assert!(store.state(INBOX).await.unwrap().unwrap().reconciled_at > 0);
    assert_window(&store, &remote).await;
}

#[tokio::test]
async fn seen_and_flagged_changes_are_copied() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 10);
    sync(&store, &remote).await.unwrap();

    remote.set_flags(INBOX, 4, false, true);
    remote.set_flags(INBOX, 5, false, false);
    sync(&store, &remote).await.unwrap();

    let flags = store.flags_from(INBOX, 1).await.unwrap();
    assert!(flags.contains(&(4, false, true)) && flags.contains(&(5, false, false)) && flags.contains(&(6, true, false)));
    assert_eq!(store.state(INBOX).await.unwrap().unwrap().unseen, Some(8));
}

#[tokio::test]
async fn a_new_uidvalidity_purges_the_mailbox() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 30);
    sync(&store, &remote).await.unwrap();

    remote.bump_validity(INBOX, 5);
    sync(&store, &remote).await.unwrap();

    let st = store.state(INBOX).await.unwrap().unwrap();
    assert_eq!((st.uid_validity, st.uid_next, st.floor_uid), (2, 6, 1));
    assert_eq!(store.count_from(INBOX, 0).await.unwrap(), 5);
    assert_window(&store, &remote).await;
}

#[tokio::test]
async fn an_interrupted_sync_leaves_an_exact_window_and_resumes() {
    let (_d, store, remote) = setup().await;
    remote.add(INBOX, 50);
    sync(&store, &remote).await.unwrap();

    remote.add(INBOX, 350);
    remote.fail_fetches_after(Some(1));
    let err = sync(&store, &remote).await.unwrap_err();
    assert!(matches!(crate::mail::MailError::of(&err), Some(crate::mail::MailError::Network(_))));

    // One chunk of 100 arrived; the floor claims only what is really there.
    let st = store.state(INBOX).await.unwrap().unwrap();
    assert_eq!((st.floor_uid, st.uid_next), (301, 401));
    assert_window(&store, &remote).await;

    remote.fail_fetches_after(None);
    backfill::run(&store, remote.as_ref(), &account(), INBOX, Duration::ZERO).await.unwrap();
    let st = store.state(INBOX).await.unwrap().unwrap();
    assert_eq!((st.floor_uid, st.complete), (1, true));
    assert_eq!(store.count_from(INBOX, 0).await.unwrap(), 400, "no duplicates, nothing lost");
    assert_window(&store, &remote).await;
}

#[tokio::test]
async fn concurrent_requests_run_one_sync() {
    let (_d, store, _) = setup().await;
    let remote = FakeRemote::with_delay(Duration::from_millis(60));
    remote.add(INBOX, 20);

    let tasks: Vec<_> = (0..4)
        .map(|_| {
            let (s, r) = (store.clone(), remote.clone());
            tokio::spawn(async move { light_sync(&s, r.as_ref(), &account(), INBOX, Freshness::Normal).await })
        })
        .collect();
    for t in tasks {
        t.await.unwrap().unwrap();
    }
    assert_eq!(remote.count(|c| c.examine), 1);
}

#[tokio::test]
async fn an_empty_mailbox_syncs_to_an_empty_complete_window() {
    let (_d, store, remote) = setup().await;
    sync(&store, &remote).await.unwrap();
    let st = store.state(INBOX).await.unwrap().unwrap();
    assert_eq!((st.floor_uid, st.uid_next, st.complete), (1, 1, true));
}
