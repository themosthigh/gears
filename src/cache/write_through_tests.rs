// DUMMY
//! Flag changes reach the saved rows and counts only after the server agreed.

use std::sync::Arc;
use std::time::Duration;

use super::fake_remote::{FakeRemote, INBOX, account};
use super::models::FolderRow;
use super::write_through::{shifted, target};
use super::{CacheHub, CachedSource};
use crate::mail::{BulkAction, Filter, MailError, MailQuery, MailSource, PageRequest};
use crate::ui::icons;

pub(super) struct Rig {
    _dir: tempfile::TempDir,
    pub(super) remote: Arc<FakeRemote>,
    pub(super) source: CachedSource,
    pub(super) hub: Arc<CacheHub>,
}

/// A writable fake server with `n` generated unread messages, all saved in the cache.
pub(super) async fn rig(n: usize) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let hub = Arc::new(CacheHub::new(dir.path().join("cache")));
    let remote = FakeRemote::new();
    remote.allow_writes();
    remote.add(INBOX, n);

    let source = CachedSource::new(remote.clone(), remote.clone(), hub.clone()).with_pace(Duration::ZERO);
    let a = account();
    let store = hub.store(&a).await.unwrap();
    store.cancel.cancel();

    let page = PageRequest { cursor: None, limit: 30, refresh: true };
    source.messages(&a, "inbox", page, MailQuery { filter: Filter::All, text: String::new() }).await.unwrap();

    // The sidebar badge and the mailbox count the UI shows for the Inbox.
    let folder = FolderRow { id: "inbox".into(), name: "Inbox".into(), icon: icons::folder::INBOX.into(), mailbox: INBOX.into(), position: 0, unread: n as u32 };
    store.save_folders(&[folder]).await.unwrap();
    store.set_unseen(INBOX, n as u32).await.unwrap();
    Rig { _dir: dir, remote, source, hub }
}

pub(super) fn ids(uids: &[u32]) -> Vec<String> {
    uids.iter().map(|u| format!("{INBOX}#{u}")).collect()
}

#[test]
fn flag_actions_map_to_columns_and_the_rest_to_nothing() {
    use super::repo_rows::Flag;
    assert!(matches!(target(&BulkAction::MarkRead), Some((Flag::Unread, false))));
    assert!(matches!(target(&BulkAction::MarkUnread), Some((Flag::Unread, true))));
    assert!(matches!(target(&BulkAction::Star), Some((Flag::Starred, true))));
    assert!(matches!(target(&BulkAction::Unstar), Some((Flag::Starred, false))));
    assert!(target(&BulkAction::Trash).is_none());

    assert_eq!((shifted(5, 2, false), shifted(5, 2, true), shifted(1, 3, false)), (3, 7, 0));
}

#[tokio::test]
async fn a_server_success_patches_flags_and_counts() {
    let r = rig(6).await;
    let a = account();
    let store = r.hub.store(&a).await.unwrap();

    r.source.apply(&a, &ids(&[2, 3]), &BulkAction::MarkRead).await.unwrap();
    r.source.apply(&a, &ids(&[3]), &BulkAction::Star).await.unwrap();

    let flags = store.flags_from(INBOX, 1).await.unwrap();
    let of = |uid: u32| flags.iter().find(|f| f.0 == uid).copied().unwrap();
    assert_eq!((of(2).1, of(3).1, of(4).1), (false, false, true), "unread follows the action");
    assert_eq!((of(3).2, of(2).2), (true, false), "only row 3 is starred");

    assert_eq!(store.state(INBOX).await.unwrap().unwrap().unseen, Some(4));
    assert_eq!(store.folders().await.unwrap()[0].unread, 4);

    // Repeating it changes nothing, and marking unread brings the count back.
    r.source.apply(&a, &ids(&[2, 3]), &BulkAction::MarkRead).await.unwrap();
    assert_eq!(store.state(INBOX).await.unwrap().unwrap().unseen, Some(4));
    r.source.apply(&a, &ids(&[2]), &BulkAction::MarkUnread).await.unwrap();
    assert_eq!(store.folders().await.unwrap()[0].unread, 5);

    // The fake server agrees with the cache.
    assert!(r.remote.row(INBOX, 2).unwrap().unread && !r.remote.row(INBOX, 3).unwrap().unread);
}

#[tokio::test]
async fn a_server_failure_leaves_the_cache_untouched() {
    let r = rig(4).await;
    let a = account();
    let store = r.hub.store(&a).await.unwrap();
    let before = store.flags_from(INBOX, 1).await.unwrap();

    r.remote.set_offline(true);
    let err = r.source.apply(&a, &ids(&[1, 2]), &BulkAction::MarkRead).await.unwrap_err();
    assert!(matches!(MailError::of(&err), Some(MailError::Network(_))));

    let mut after = store.flags_from(INBOX, 1).await.unwrap();
    let mut before = before;
    (before.sort(), after.sort());
    assert_eq!(after, before);
    assert_eq!(store.state(INBOX).await.unwrap().unwrap().unseen, Some(4));
    assert_eq!(store.folders().await.unwrap()[0].unread, 4);
}

#[tokio::test]
async fn capabilities_come_from_the_wrapped_source() {
    let r = rig(1).await;
    assert!(r.source.capabilities().flags && r.source.capabilities().move_);
    assert!(!r.source.read_only());
}
