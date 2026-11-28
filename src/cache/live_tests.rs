// DUMMY
//! Live mail through the decorator against the fake server (faker data only).

use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use futures::stream::BoxStream;
use futures::StreamExt;

use super::fake_remote::{ALL, FakeRemote, INBOX, account};
use super::source::live::next_backoff;
use super::{CacheHub, CachedSource, Store};
use crate::mail::{MailQuery, MailSource, PageRequest, split_id};

/// Short enough that a test never waits, long enough not to spin.
const POLL: Duration = Duration::from_millis(40);
const PATIENCE: Duration = Duration::from_secs(5);

struct Rig {
    _dir: tempfile::TempDir,
    remote: Arc<FakeRemote>,
    source: CachedSource,
    store: Arc<Store>,
}

/// A rig on a small mailbox (so the backfill has nothing to do) with the store left running.
async fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let hub = Arc::new(CacheHub::new(dir.path().join("cache")));
    let remote = FakeRemote::new();
    let source = CachedSource::new(remote.clone(), remote.clone(), hub.clone()).with_live_wait(POLL);
    let store = hub.store(&account()).await.unwrap();
    Rig { _dir: dir, remote, source, store }
}

fn first_page() -> PageRequest {
    PageRequest { cursor: None, limit: 30, refresh: false }
}

/// Opens the inbox (one sync, as the UI does) and starts watching it.
async fn watching(r: &Rig) -> Pin<Box<BoxStream<'static, ()>>> {
    let a = account();
    r.source.messages(&a, "inbox", PageRequest { refresh: true, ..first_page() }, MailQuery::default()).await.unwrap();
    Box::pin(r.source.watch(&a, "inbox").await.expect("the inbox can be watched"))
}

async fn tick(stream: &mut Pin<Box<BoxStream<'static, ()>>>) -> Option<()> {
    tokio::time::timeout(PATIENCE, stream.next()).await.expect("a tick in time")
}

fn top_uids(page: &crate::mail::Page<crate::mail::MessageSummary>, n: usize) -> Vec<u32> {
    page.items.iter().take(n).map(|m| split_id(&m.id).unwrap().1).collect()
}

#[tokio::test]
async fn new_mail_ticks_after_the_cache_took_it_in() {
    let r = rig().await;
    r.remote.add(INBOX, 5);
    let mut stream = watching(&r).await;

    let fetched = r.remote.count(|c| c.fetch_rows);
    let added = r.remote.add(INBOX, 2);
    tick(&mut stream).await.expect("new mail ticks");

    let saved = r.source.cached_messages(&account(), "inbox", first_page(), MailQuery::default()).await.unwrap();
    assert_eq!(top_uids(&saved, 2), [added[1], added[0]], "the two new rows lead");
    assert_eq!(saved.items.len(), 7);

    // Incremental: one more fetch for the two new rows, not a reload.
    assert_eq!(r.remote.count(|c| c.fetch_rows) - fetched, 1);
    assert_eq!(r.remote.count(|c| c.all_uids), 0);
}

#[tokio::test]
async fn quiet_polls_do_not_tick() {
    let r = rig().await;
    r.remote.add(INBOX, 3);
    let mut stream = watching(&r).await;

    // Several polls pass, none finds anything.
    assert!(tokio::time::timeout(POLL * 6, stream.next()).await.is_err());

    r.remote.add(INBOX, 1);
    tick(&mut stream).await.expect("then new mail ticks");
}

#[tokio::test]
async fn an_expunge_ticks_too() {
    let r = rig().await;
    let uids = r.remote.add(INBOX, 4);
    let mut stream = watching(&r).await;

    r.remote.expunge(INBOX, &uids[..1]);
    tick(&mut stream).await.expect("the count moved");
}

#[tokio::test]
async fn offline_waits_quietly_and_recovers() {
    let r = rig().await;
    r.remote.add(INBOX, 3);
    let mut stream = watching(&r).await;

    r.remote.set_offline(true);
    assert!(tokio::time::timeout(POLL * 4, stream.next()).await.is_err(), "no tick, no panic");

    r.remote.add(INBOX, 1);
    r.remote.set_offline(false);
    tick(&mut stream).await.expect("the mail that came while offline ticks");
}

#[tokio::test]
async fn a_silent_server_cannot_block_cancelling() {
    let r = rig().await;
    r.remote.add(INBOX, 3);
    let mut stream = watching(&r).await;

    r.remote.hang(&["wait_for_change"]);
    let store = r.store.clone();
    tokio::spawn(async move {
        tokio::time::sleep(POLL).await;
        store.cancel.cancel();
    });
    assert_eq!(tick(&mut stream).await, None, "the stream ends");
}

#[tokio::test]
async fn views_without_a_mailbox_of_their_own_watch_all_mail() {
    let r = rig().await;
    r.remote.add(ALL, 2);
    let a = account();
    for view in ["today", "starred", "all"] {
        assert!(r.source.watch(&a, view).await.is_some(), "{view}");
    }
}

#[test]
fn the_backoff_doubles_up_to_the_cap() {
    let cap = Duration::from_secs(60);
    let steps: Vec<u64> = std::iter::successors(Some(Duration::from_secs(2)), |d| Some(next_backoff(*d, cap)))
        .take(7)
        .map(|d| d.as_secs())
        .collect();
    assert_eq!(steps, [2, 4, 8, 16, 32, 60, 60]);
}
