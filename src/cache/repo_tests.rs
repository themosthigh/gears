// DUMMY
//! The repo layer on temp-file databases.

use crate::ui::icons;
use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use fake::faker::lorem::en::Word;

use super::convert::{row_from_remote, summary_of, to_db_id, from_db_id};
use super::models::*;
use super::testing::remote_row;
use super::repo_rows::PageQuery;
use super::{Store, paths};

async fn open() -> (tempfile::TempDir, Store, String) {
    let dir = tempfile::tempdir().unwrap();
    let email: String = SafeEmail().fake();
    let store = Store::open(&paths::db_path(dir.path(), &email), &email).await.unwrap();
    (dir, store, email)
}

fn pq(unread: Option<bool>, starred: Option<bool>, before: Option<u32>, limit: usize) -> PageQuery {
    PageQuery { unread, starred, before, limit, ..PageQuery::default() }
}

fn state(mailbox: &str, floor: u32, next: u32) -> MailboxState {
    MailboxState {
        mailbox: mailbox.into(),
        uid_validity: 7,
        uid_next: next,
        highest_modseq: None,
        exists_count: next - floor,
        floor_uid: floor,
        complete: false,
        unseen: Some(3),
        synced_at: 10,
        reconciled_at: 0,
        touched_at: 10,
    }
}

fn rows(mailbox: &str, uids: std::ops::RangeInclusive<u32>) -> Vec<MessageRow> {
    uids.map(|u| row_from_remote(mailbox, &remote_row(u, u % 2 == 0, u % 5 == 0))).collect()
}

#[tokio::test]
async fn a_window_commits_and_pages_newest_first() {
    let (_d, s, _) = open().await;
    s.commit_window(&rows("INBOX", 1..=1200), &[], &state("INBOX", 1, 1201), None).await.unwrap();

    let first = s.page("INBOX", &pq(None, None, None, 30)).await.unwrap();
    assert_eq!(first.iter().map(|r| r.uid).collect::<Vec<_>>(), (1171..=1200).rev().collect::<Vec<_>>());

    let next = s.page("INBOX", &pq(None, None, Some(1171), 30)).await.unwrap();
    assert_eq!((next[0].uid, next.len()), (1170, 30));
    assert_eq!(s.state("INBOX").await.unwrap().unwrap().floor_uid, 1);
}

#[tokio::test]
async fn filters_pick_unread_read_and_starred() {
    let (_d, s, _) = open().await;
    s.commit_window(&rows("INBOX", 1..=20), &[], &state("INBOX", 1, 21), None).await.unwrap();

    let unread = s.page("INBOX", &pq(Some(true), None, None, 100)).await.unwrap();
    let read = s.page("INBOX", &pq(Some(false), None, None, 100)).await.unwrap();
    let starred = s.page("INBOX", &pq(None, Some(true), None, 100)).await.unwrap();

    assert!(unread.iter().all(|r| r.uid % 2 == 0) && unread.len() == 10);
    assert!(read.iter().all(|r| r.uid % 2 == 1) && read.len() == 10);
    assert_eq!(starred.iter().map(|r| r.uid).collect::<Vec<_>>(), vec![20, 15, 10, 5]);
}

#[tokio::test]
async fn upserting_again_replaces_and_does_not_duplicate() {
    let (_d, s, _) = open().await;
    s.commit_window(&rows("INBOX", 1..=5), &[], &state("INBOX", 1, 6), None).await.unwrap();

    let mut again = rows("INBOX", 3..=7);
    again[0].subject = Word().fake();
    let subject = again[0].subject.clone();
    s.commit_window(&again, &[], &state("INBOX", 1, 8), None).await.unwrap();

    assert_eq!(s.count_from("INBOX", 0).await.unwrap(), 7);
    let page = s.page("INBOX", &pq(None, None, Some(4), 1)).await.unwrap();
    assert_eq!((page[0].uid, page[0].subject.clone()), (3, subject));
}

#[tokio::test]
async fn flag_updates_removals_and_the_window_are_exact() {
    let (_d, s, _) = open().await;
    s.commit_window(&rows("INBOX", 1..=10), &[], &state("INBOX", 1, 11), None).await.unwrap();

    s.set_flags("INBOX", &[1, 3], super::repo_rows::Flag::Unread, true).await.unwrap();
    s.set_flags("INBOX", &[2], super::repo_rows::Flag::Starred, true).await.unwrap();
    let flags = s.flags_from("INBOX", 1).await.unwrap();
    assert!(flags.contains(&(1, true, false)) && flags.contains(&(2, true, true)));

    s.remove_uids("INBOX", &[4, 5, 6]).await.unwrap();
    s.remove_below("INBOX", 3).await.unwrap();
    let mut left = s.uids_from("INBOX", 0).await.unwrap();
    left.sort_unstable();
    assert_eq!(left, vec![3, 7, 8, 9, 10]);
}

#[tokio::test]
async fn purge_forgets_one_mailbox_only() {
    let (_d, s, _) = open().await;
    s.commit_window(&rows("INBOX", 1..=5), &[], &state("INBOX", 1, 6), None).await.unwrap();
    s.commit_window(&rows("&AOk-t&AOk-", 1..=5), &[], &state("&AOk-t&AOk-", 1, 6), None).await.unwrap();

    s.purge_mailbox("INBOX").await.unwrap();

    assert!(s.state("INBOX").await.unwrap().is_none());
    assert_eq!(s.count_from("INBOX", 0).await.unwrap(), 0);
    // Raw modified UTF-7 names are kept verbatim as keys.
    assert_eq!(s.count_from("&AOk-t&AOk-", 0).await.unwrap(), 5);
}

#[tokio::test]
async fn gmail_ids_above_i64_max_survive_and_threads_join_rows() {
    let (_d, s, _) = open().await;
    let big: u64 = u64::MAX - 5;
    let mut r = remote_row(1, true, false);
    r.thrid = Some(big);
    let row = row_from_remote("INBOX", &r);
    let thread = ThreadRow { thrid: to_db_id(big), count: 3, participants: "Ana, me".into(), updated_at: 1, exact: true };

    s.commit_window(&[row], &[thread], &state("INBOX", 1, 2), None).await.unwrap();

    let stored = s.page("INBOX", &pq(None, None, None, 1)).await.unwrap().remove(0);
    assert_eq!(from_db_id(stored.thrid.unwrap()), big);
    let threads = s.threads(&[stored.thrid.unwrap()]).await.unwrap();
    let summary = summary_of(&stored, threads.get(&stored.thrid.unwrap()));
    assert_eq!((summary.thread_count, summary.participants.as_str()), (3, "Ana, me"));
}

#[tokio::test]
async fn folders_replace_and_counts_update() {
    let (_d, s, _) = open().await;
    let f = |id: &str, pos: i64| FolderRow { id: id.into(), name: id.into(), icon: icons::folder::LABEL.into(), mailbox: format!("mb-{id}"), position: pos, unread: 0 };

    s.save_folders(&[f("inbox", 1), f("all", 0)]).await.unwrap();
    s.save_counts(&[("inbox".to_string(), 4u32)].into_iter().collect()).await.unwrap();
    let list = s.folders().await.unwrap();
    assert_eq!(list.iter().map(|r| (r.id.as_str(), r.unread)).collect::<Vec<_>>(), vec![("all", 0), ("inbox", 4)]);
    assert_eq!(s.mailbox_of("inbox").await.unwrap().as_deref(), Some("mb-inbox"));

    s.save_folders(&[f("sent", 0)]).await.unwrap();
    assert_eq!(s.folders().await.unwrap().len(), 1);
}
