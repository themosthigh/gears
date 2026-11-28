// DUMMY
//! A warm cache: the saved page and message come without asking the server.

use std::sync::Arc;
use std::time::Duration;

use super::fake_remote::{FakeRemote, INBOX, account};
use super::{CacheHub, CachedSource};
use crate::mail::{Filter, MailQuery, MailSource, PageRequest};

fn first() -> PageRequest {
    PageRequest { cursor: None, limit: 30, refresh: false }
}

fn all() -> MailQuery {
    MailQuery { filter: Filter::All, text: String::new() }
}

/// The prefetch runs detached: waits for it to have saved `n` bodies.
async fn wait_for_bodies(hub: &CacheHub, n: u64) {
    let store = hub.store(&account()).await.unwrap();
    for _ in 0..500 {
        if store.bodies_count().await.unwrap() >= n {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(store.bodies_count().await.unwrap(), n, "the prefetch saved what it should");
}

/// A source with one session's worth of work done (page synced, bodies
/// prefetched by the background task), then a "restart": a new source over
/// the same hub, as if the app was started again.
async fn warm() -> (tempfile::TempDir, Arc<FakeRemote>, CachedSource, Arc<CacheHub>) {
    let dir = tempfile::tempdir().unwrap();
    let hub = Arc::new(CacheHub::new(dir.path().join("cache")));
    let remote = FakeRemote::new();
    remote.add(INBOX, 40);

    let first_run = CachedSource::new(remote.clone(), remote.clone(), hub.clone()).with_pace(Duration::ZERO);
    first_run.messages(&account(), "inbox", first(), all()).await.unwrap();

    wait_for_bodies(&hub, 40).await;

    let restarted = CachedSource::new(remote.clone(), remote.clone(), hub.clone()).with_pace(Duration::ZERO);
    (dir, remote, restarted, hub)
}

#[tokio::test]
async fn a_saved_message_opens_without_a_whole_message_fetch() {
    let (_d, remote, source, _hub) = warm().await;
    let (fetched, read, calls) = (remote.count(|c| c.fetch_message), remote.count(|c| c.read_message), remote.calls().len());

    let id = format!("{INBOX}#7");
    let saved = source.cached_message(&account(), &id).await.expect("saved by the prefetch");
    assert_eq!(saved.summary.id, id);

    assert_eq!(remote.count(|c| c.fetch_message), fetched, "no fetch for a saved message");
    assert_eq!(remote.count(|c| c.read_message), read);
    assert_eq!(remote.calls().len(), calls, "the server was not asked at all");

    // The fresh copy is the same message: the reader has nothing to redraw.
    assert_eq!(source.message(&account(), &id).await.unwrap(), saved);
}

#[tokio::test]
async fn the_first_page_is_answered_from_the_database_before_the_server_is_asked() {
    let (_d, remote, source, hub) = warm().await;
    // Pretend the last sync is old (a refresh reuses one younger than 2 s).
    hub.store(&account()).await.unwrap().locks.slot(INBOX).lock().await.finished = None;
    let before = remote.calls().len();

    let saved = source.cached_messages(&account(), "inbox", first(), all()).await.expect("saved page");
    assert_eq!(saved.items.len(), 30);
    assert_eq!(remote.calls().len(), before, "no server call for the saved page");

    let refresh = PageRequest { refresh: true, ..first() };
    let fresh = source.messages(&account(), "inbox", refresh, all()).await.unwrap();
    assert!(remote.calls().len() > before, "the authoritative page does ask");
    assert_eq!(fresh.items, saved.items, "nothing changed, so the list has nothing to redraw");
}

#[tokio::test]
async fn a_saved_conversation_opens_from_any_message_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let hub = Arc::new(CacheHub::new(dir.path().join("cache")));
    let remote = FakeRemote::new();
    let uids = remote.add(INBOX, 3);
    // The newest two are one conversation.
    for u in &uids[1..] {
        remote.with(|i| i.boxes.get_mut(INBOX).unwrap().rows.get_mut(u).unwrap().thrid = Some(5));
    }
    let source = CachedSource::new(remote.clone(), remote.clone(), hub.clone()).with_pace(Duration::ZERO);
    source.messages(&account(), "inbox", first(), all()).await.unwrap();
    wait_for_bodies(&hub, 2).await;

    for uid in [2, 3] {
        let id = format!("{INBOX}#{uid}");
        let m = source.cached_message(&account(), &id).await.expect("one body serves both");
        assert_eq!(m.summary.id, id, "shown as the message that was asked for");
    }
}
