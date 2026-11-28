// DUMMY
//! The cached first page and the foreground never wait on the network or on
//! background work, and a sync on a big mailbox converges. Faker data only.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::timeout;

use super::fake_remote::{FakeRemote, INBOX, account};
use super::sync::{Freshness, light_sync};
use super::{CacheHub, CachedSource, backfill, background};
use crate::mail::{Filter, MailError, MailQuery, MailSource, PageRequest};

const QUICK: Duration = Duration::from_millis(500);

struct Rig {
    _dir: tempfile::TempDir,
    remote: Arc<FakeRemote>,
    source: Arc<CachedSource>,
    hub: Arc<CacheHub>,
}

async fn rig(sync_timeout: Duration) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let hub = Arc::new(CacheHub::new(dir.path().join("cache")));
    let remote = FakeRemote::new();
    let source = CachedSource::new(remote.clone(), remote.clone(), hub.clone()).with_pace(Duration::ZERO).with_sync_timeout(sync_timeout);
    Rig { _dir: dir, remote, source: Arc::new(source), hub }
}

fn req(refresh: bool) -> PageRequest {
    PageRequest { cursor: None, limit: 30, refresh }
}

fn all() -> MailQuery {
    MailQuery { filter: Filter::All, text: String::new() }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_saved_page_never_waits_for_a_silent_server() {
    let r = rig(Duration::from_secs(15)).await;
    r.remote.add(INBOX, 1200);
    let a = account();
    r.source.messages(&a, "inbox", req(true), all()).await.unwrap();

    // Every call to the server now hangs; a refresh, a backfill and a prefetch pile up behind it.
    r.remote.hang(&["examine", "uids_since", "all_uids", "flag_sets", "fetch_rows", "fetch_snippets", "members", "unseen", "fetch_message"]);
    let source = r.source.clone();
    let stuck = tokio::spawn(async move { source.messages(&account(), "inbox", req(true), all()).await });
    let store = r.hub.store(&a).await.unwrap();
    background::start(store.clone(), r.remote.clone(), a.clone(), INBOX.into(), Duration::ZERO);
    tokio::time::sleep(Duration::from_millis(100)).await;

    let saved = timeout(QUICK, r.source.cached_messages(&a, "inbox", req(false), all())).await.expect("cached read waited");
    assert_eq!(saved.expect("saved rows").items.len(), 30);
    stuck.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hung_sync_answers_from_saved_mail_with_a_notice() {
    let r = rig(Duration::from_millis(200)).await;
    r.remote.add(INBOX, 100);
    let a = account();
    r.source.messages(&a, "inbox", req(true), all()).await.unwrap();

    // Let the next request sync again (a sync just finished).
    r.hub.store(&a).await.unwrap().locks.slot(INBOX).lock().await.finished = None;
    r.remote.hang(&["examine"]);
    let began = std::time::Instant::now();
    let res = timeout(Duration::from_secs(5), r.source.messages(&a, "inbox", req(true), all())).await.expect("spinner forever");
    assert!(began.elapsed() < Duration::from_secs(2));
    assert_eq!(MailError::of(&res.expect_err("a notice")), Some(&MailError::Stale));

    // Nothing saved at all: a plain network error instead.
    let empty = rig(Duration::from_millis(200)).await;
    empty.remote.add(INBOX, 5);
    empty.remote.hang(&["examine"]);
    let err = empty.source.messages(&a, "inbox", req(true), all()).await.expect_err("an error");
    assert!(matches!(MailError::of(&err), Some(MailError::Network(_))));
}

async fn partial_window() -> (tempfile::TempDir, Arc<super::Store>, Arc<FakeRemote>) {
    let (dir, store, remote) = super::sync_tests::setup().await;
    remote.add(INBOX, 1500);
    light_sync(&store, remote.as_ref(), &account(), INBOX, Freshness::Refresh).await.unwrap();
    assert!(!store.state(INBOX).await.unwrap().unwrap().complete);
    (dir, store, remote)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_backfill_waits_for_the_foreground() {
    let (_d, store, remote) = partial_window().await;

    // A foreground request is active: the backfill does not start a single call.
    let guard = store.gate.enter();
    let (s2, rm) = (store.clone(), remote.clone());
    let job = tokio::spawn(async move { backfill::run(&s2, rm.as_ref(), &account(), INBOX, Duration::ZERO).await });
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(remote.count(|c| c.all_uids), 0);

    drop(guard);
    timeout(Duration::from_secs(10), job).await.unwrap().unwrap().unwrap();
    assert!(remote.count(|c| c.all_uids) > 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_backfill_holds_no_lock_across_the_network() {
    let (_d, store, remote) = partial_window().await;
    remote.hang(&["fetch_rows"]);

    let (s2, rm) = (store.clone(), remote.clone());
    let hung = tokio::spawn(async move { backfill::run(&s2, rm.as_ref(), &account(), INBOX, Duration::ZERO).await });
    tokio::time::sleep(Duration::from_millis(200)).await;

    // The mailbox lock (a foreground sync needs it) and the writer are free while the fetch hangs.
    let slot = store.locks.slot(INBOX);
    timeout(QUICK, slot.lock()).await.expect("backfill held the mailbox lock over the network");
    timeout(QUICK, store.writer.lock()).await.expect("backfill held the writer over the network");
    hung.abort();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_sync_of_a_big_mailbox_is_cheap() {
    let dir = tempfile::tempdir().unwrap();
    let hub = CacheHub::new(dir.path().join("cache"));
    let remote = FakeRemote::new();
    remote.add(INBOX, 30_000);
    let a = account();
    let store = hub.store(&a).await.unwrap();

    light_sync(&store, remote.as_ref(), &a, INBOX, Freshness::Refresh).await.unwrap();
    let first = store.state(INBOX).await.unwrap().unwrap();
    assert!(first.synced_at > 0 && first.floor_uid > 1);
    let calls = |r: &FakeRemote| r.count(|c| (c.examine, c.uids_since, c.flag_sets, c.fetch_rows, c.fetch_snippets, c.all_uids, c.rows_sent));
    let before = calls(&remote);

    store.locks.slot(INBOX).lock().await.finished = None;
    light_sync(&store, remote.as_ref(), &a, INBOX, Freshness::Refresh).await.unwrap();
    let after = calls(&remote);

    // examine + one tiny search + the window's flag searches; no rows, no listing of the mailbox.
    assert_eq!((after.0 - before.0, after.1 - before.1), (1, 1));
    assert_eq!((after.3, after.4, after.5, after.6), (before.3, before.4, before.5, before.6));
    assert!(after.2 - before.2 <= 1);
}
