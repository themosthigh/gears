// DUMMY
//! Opened messages: kept, served offline, capped.

use std::sync::Arc;

use fake::Fake;
use fake::faker::lorem::en::Paragraph;

use super::fake_remote::{FakeRemote, INBOX, account};
use super::{BODY_MAX, CacheHub, CachedSource};
use crate::mail::{Filter, MailQuery, MailSource, Message, MessageSummary, PageRequest};

async fn rig() -> (tempfile::TempDir, Arc<FakeRemote>, CachedSource, Arc<CacheHub>) {
    let dir = tempfile::tempdir().unwrap();
    let hub = Arc::new(CacheHub::new(dir.path().join("cache")));
    let remote = FakeRemote::new();
    remote.add(INBOX, 5);
    let source = CachedSource::new(remote.clone(), remote.clone(), hub.clone());
    hub.store(&account()).await.unwrap().cancel.cancel();
    let page = PageRequest { cursor: None, limit: 30, refresh: true };
    source.messages(&account(), "inbox", page, MailQuery { filter: Filter::All, text: String::new() }).await.unwrap();
    (dir, remote, source, hub)
}

#[tokio::test]
async fn an_opened_message_is_kept_and_served_offline() {
    let (_d, remote, source, _hub) = rig().await;
    let a = account();
    let id = format!("{INBOX}#3");
    assert!(source.cached_message(&a, &id).await.is_none());

    let live = source.message(&a, &id).await.unwrap();
    remote.set_offline(true);

    assert!(source.message(&a, &id).await.is_err());
    assert_eq!(source.cached_message(&a, &id).await.unwrap(), live);
}

#[tokio::test]
async fn the_saved_copy_shows_the_flags_the_window_knows() {
    let (_d, remote, source, hub) = rig().await;
    let a = account();
    let id = format!("{INBOX}#2");
    source.message(&a, &id).await.unwrap();

    // The window learns the message was read elsewhere.
    remote.set_flags(INBOX, 2, false, true);
    let store = hub.store(&a).await.unwrap();
    store.set_flags(INBOX, &[2], super::repo_rows::Flag::Unread, false).await.unwrap();
    store.set_flags(INBOX, &[2], super::repo_rows::Flag::Starred, true).await.unwrap();

    let saved = source.cached_message(&a, &id).await.unwrap();
    assert!(!saved.summary.unread && saved.summary.starred);
}

#[tokio::test]
async fn bodies_over_the_cap_are_not_kept() {
    let (_d, _remote, _source, hub) = rig().await;
    let store = hub.store(&account()).await.unwrap();
    let big = Message { summary: MessageSummary::default(), to: String::new(), body: "x".repeat(BODY_MAX + 1), thread: vec![] };
    let small = Message { body: Paragraph(1..2).fake(), ..big.clone() };

    assert!(!store.save_message(INBOX, 1, None, &big).await.unwrap());
    assert!(store.saved_message(INBOX, 1).await.unwrap().is_none());
    assert!(store.save_message(INBOX, 2, None, &small).await.unwrap());
    assert!(store.bodies_size().await.unwrap() > 0);
}
