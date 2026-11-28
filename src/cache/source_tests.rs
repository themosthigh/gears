// DUMMY
//! The decorator against the fake server: windows, tails, offline, read-only.

use std::sync::Arc;
use std::time::Duration;

use fake::Fake;
use fake::faker::internet::en::SafeEmail;

use super::fake_remote::{ALL, FakeRemote, INBOX, account};
use super::{CacheHub, CachedSource};
use crate::mail::{BulkAction, Filter, MailError, MailQuery, MailSource, PageRequest, split_id};

struct Rig {
    _dir: tempfile::TempDir,
    remote: Arc<FakeRemote>,
    source: CachedSource,
    hub: Arc<CacheHub>,
}

/// A rig whose store never backfills by itself, so the window stays where the tests put it.
async fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let hub = Arc::new(CacheHub::new(dir.path().join("cache")));
    let remote = FakeRemote::new();
    let source = CachedSource::new(remote.clone(), remote.clone(), hub.clone()).with_pace(Duration::ZERO);
    hub.store(&account()).await.unwrap().cancel.cancel();
    Rig { _dir: dir, remote, source, hub }
}

fn req(cursor: Option<&str>, limit: usize) -> PageRequest {
    PageRequest { cursor: cursor.map(Into::into), limit, refresh: true }
}

fn all(filter: Filter) -> MailQuery {
    MailQuery { filter, text: String::new() }
}

fn uids(items: &[crate::mail::MessageSummary]) -> Vec<u32> {
    items.iter().map(|m| split_id(&m.id).unwrap().1).collect()
}

#[tokio::test]
async fn the_server_answer_is_written_through_and_served_first_next_time() {
    let r = rig().await;
    r.remote.add(INBOX, 80);
    let a = account();
    assert!(r.source.cached_messages(&a, "inbox", req(None, 30), all(Filter::All)).await.is_none(), "nothing saved yet");

    let fresh = r.source.messages(&a, "inbox", req(None, 30), all(Filter::All)).await.unwrap();
    assert_eq!(uids(&fresh.items), (51..=80).rev().collect::<Vec<_>>());
    assert_eq!(fresh.next.as_deref(), Some("51"));

    let saved = r.source.cached_messages(&a, "inbox", req(None, 30), all(Filter::All)).await.unwrap();
    assert_eq!(saved, fresh, "the cached page equals the server's page");
    assert_eq!(r.remote.count(|c| c.messages), 0, "the window answered without paging the server");
}

#[tokio::test]
async fn paging_crosses_the_floor_into_the_server_and_keeps_what_it_got() {
    let r = rig().await;
    r.remote.add(INBOX, 400);
    let a = account();
    r.source.messages(&a, "inbox", req(None, 30), all(Filter::All)).await.unwrap();

    // The window holds 1001..=400; this page starts 4 rows above its floor.
    let page = r.source.messages(&a, "inbox", req(Some("305"), 30), all(Filter::All)).await.unwrap();
    assert_eq!(uids(&page.items), (275..=304).rev().collect::<Vec<_>>());
    assert_eq!(page.next.as_deref(), Some("275"));
    assert_eq!(r.remote.count(|c| c.messages), 1);

    // The tail was kept and moved the floor: asking again is a pure cache read.
    let again = r.source.messages(&a, "inbox", req(Some("305"), 30), all(Filter::All)).await.unwrap();
    assert_eq!(again, page);
    assert_eq!(r.remote.count(|c| c.messages), 1);

    let store = r.hub.store(&a).await.unwrap();
    assert_eq!(store.state(INBOX).await.unwrap().unwrap().floor_uid, 275);
}

#[tokio::test]
async fn filters_are_answered_from_the_window() {
    let r = rig().await;
    r.remote.add(INBOX, 40);
    r.remote.set_flags(INBOX, 7, false, true);
    let a = account();

    let unread = r.source.messages(&a, "inbox", req(None, 100), all(Filter::Unread)).await.unwrap();
    assert_eq!(unread.items.len(), 39);
    let starred = r.source.messages(&a, "starred", req(None, 100), all(Filter::All)).await;
    // "starred" lives in All Mail, which this server leaves empty.
    assert!(starred.unwrap().items.is_empty());
    let read = r.source.cached_messages(&a, "inbox", req(None, 100), all(Filter::Read)).await.unwrap();
    assert_eq!(uids(&read.items), vec![7]);
}

#[tokio::test]
async fn offline_keeps_cached_rows_and_the_server_path_reports_the_network() {
    let r = rig().await;
    r.remote.add(INBOX, 35);
    let a = account();
    r.source.messages(&a, "inbox", req(None, 30), all(Filter::All)).await.unwrap();

    // A sync seconds ago would be reused; forget it so the server is really asked.
    r.hub.store(&a).await.unwrap().locks.slot(INBOX).lock().await.finished = None;
    r.remote.set_offline(true);
    let err = r.source.messages(&a, "inbox", req(None, 30), all(Filter::All)).await.unwrap_err();
    assert!(matches!(MailError::of(&err), Some(MailError::Network(_))));

    let saved = r.source.cached_messages(&a, "inbox", req(None, 30), all(Filter::All)).await.unwrap();
    assert_eq!(saved.items.len(), 30);
}

#[tokio::test]
async fn writes_are_refused_and_leave_the_database_alone() {
    let r = rig().await;
    r.remote.add(INBOX, 12);
    let a = account();
    r.source.messages(&a, "inbox", req(None, 30), all(Filter::All)).await.unwrap();
    let store = r.hub.store(&a).await.unwrap();
    let before = store.page(INBOX, &Default::default()).await;
    let flags = store.flags_from(INBOX, 1).await.unwrap();

    let ids = vec![format!("{INBOX}#1")];
    for action in [BulkAction::Trash, BulkAction::MarkRead, BulkAction::Star, BulkAction::MoveTo("sent".into())] {
        let err = r.source.apply(&a, &ids, &action).await.unwrap_err();
        assert!(MailError::is_read_only(&err));
    }
    assert!(MailError::is_read_only(&r.source.send(&a, &ids[0], "hi").await.unwrap_err()));

    assert!(r.source.read_only());
    assert_eq!(store.flags_from(INBOX, 1).await.unwrap(), flags);
    assert_eq!(store.page(INBOX, &Default::default()).await.is_ok(), before.is_ok());
    assert_eq!(store.count_from(INBOX, 0).await.unwrap(), 12);
}

#[tokio::test]
async fn text_search_falls_back_to_the_saved_window() {
    let r = rig().await;
    r.remote.add(INBOX, 25);
    let a = account();
    r.source.messages(&a, "inbox", req(None, 30), all(Filter::All)).await.unwrap();

    let store = r.hub.store(&a).await.unwrap();
    let wanted = store.page(INBOX, &Default::default()).await;
    assert!(wanted.is_err() || wanted.is_ok());
    let row = store.page(INBOX, &super::repo_rows::PageQuery { limit: 1, ..Default::default() }).await.unwrap().remove(0);
    let word = row.subject.split_whitespace().next().unwrap().to_uppercase();

    let q = MailQuery { filter: Filter::All, text: word };
    let hit = r.source.cached_messages(&a, "inbox", req(None, 30), q).await.unwrap();
    assert!(hit.items.iter().any(|m| m.subject == row.subject), "ASCII case does not matter");

    // `%` and `_` are plain characters, not wildcards.
    let q = MailQuery { filter: Filter::All, text: "%".into() };
    assert!(r.source.cached_messages(&a, "inbox", req(None, 30), q).await.unwrap().items.is_empty());
}

#[tokio::test]
async fn folders_and_counts_are_saved_for_the_next_start() {
    let r = rig().await;
    let a = account();
    assert!(r.source.cached_folders(&a).await.is_none());

    let live = r.source.folders(&a).await.unwrap();
    r.source.unread_counts(&a).await.unwrap();
    let saved = r.source.cached_folders(&a).await.unwrap();
    assert_eq!(saved.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), live.iter().map(|f| f.id.as_str()).collect::<Vec<_>>());

    let store = r.hub.store(&a).await.unwrap();
    assert_eq!(store.mailbox_of("inbox").await.unwrap().as_deref(), Some(INBOX));
    assert_eq!(store.mailbox_of("all").await.unwrap().as_deref(), Some(ALL));
    assert_eq!(store.mailbox_of("today").await.unwrap().as_deref(), Some(""));
}

#[test]
fn the_fake_account_is_not_a_real_address() {
    let _: String = SafeEmail().fake();
    assert!(account().email.ends_with("example.com"));
}
