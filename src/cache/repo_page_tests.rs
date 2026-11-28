//! Conversations fold into one list row: the newest message of each thread.

use fake::Fake;
use fake::faker::internet::en::SafeEmail;

use super::convert::row_from_remote;
use super::models::{MailboxState, MessageRow};
use super::repo_rows::PageQuery;
use super::testing::remote_row;
use super::{Store, paths};

async fn open() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let email: String = SafeEmail().fake();
    let store = Store::open(&paths::db_path(dir.path(), &email), &email).await.unwrap();
    (dir, store)
}

fn state(next: u32) -> MailboxState {
    MailboxState {
        mailbox: "INBOX".into(),
        uid_validity: 7,
        uid_next: next,
        highest_modseq: None,
        exists_count: next - 1,
        floor_uid: 1,
        complete: true,
        unseen: None,
        synced_at: 10,
        reconciled_at: 0,
        touched_at: 10,
    }
}

/// UIDs 1..=`n`, where each uid in `replies` joins the thread of uid 1.
fn rows(n: u32, replies: &[u32], unread: impl Fn(u32) -> bool) -> Vec<MessageRow> {
    (1..=n)
        .map(|u| {
            let mut r = remote_row(u, unread(u), false);
            if replies.contains(&u) {
                r.thrid = Some(1_001);
            }
            row_from_remote("INBOX", &r)
        })
        .collect()
}

fn uids(rows: &[MessageRow]) -> Vec<u32> {
    rows.iter().map(|r| r.uid).collect()
}

#[tokio::test]
async fn a_reply_replaces_its_thread_in_the_page() {
    let (_d, s) = open().await;
    s.commit_window(&rows(5, &[1, 4], |_| false), &[], &state(6), None).await.unwrap();

    let page = s.page("INBOX", &PageQuery { limit: 30, ..Default::default() }).await.unwrap();
    assert_eq!(uids(&page), vec![5, 4, 3, 2]);
}

#[tokio::test]
async fn the_newest_row_that_matches_the_filter_stands_for_the_thread() {
    let (_d, s) = open().await;
    // The reply (4) is read; the first message (1) is still unread.
    s.commit_window(&rows(5, &[1, 4], |u| u == 1), &[], &state(6), None).await.unwrap();

    let q = PageQuery { unread: Some(true), limit: 30, ..Default::default() };
    assert_eq!(uids(&s.page("INBOX", &q).await.unwrap()), vec![1]);
}

#[tokio::test]
async fn paging_past_a_folded_thread_loses_no_conversation() {
    let (_d, s) = open().await;
    s.commit_window(&rows(5, &[1, 4], |_| false), &[], &state(6), None).await.unwrap();

    let q = PageQuery { before: Some(4), limit: 30, ..Default::default() };
    assert_eq!(uids(&s.page("INBOX", &q).await.unwrap()), vec![3, 2]);
}
