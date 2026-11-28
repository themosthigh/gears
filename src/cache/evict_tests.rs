// DUMMY
//! Eviction: LRU bodies, window trimming, idle mailboxes.

use fake::Fake;
use fake::faker::internet::en::SafeEmail;

use super::convert::row_from_remote;
use super::evict::{Limits, run};
use super::models::{MailboxState, MessageRow};
use super::testing::remote_row;
use super::{Store, paths};
use crate::mail::Message;

async fn open() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let email: String = SafeEmail().fake();
    let store = Store::open(&paths::db_path(dir.path(), &email), &email).await.unwrap();
    (dir, store)
}

fn limits() -> Limits {
    Limits { body_budget: u64::MAX, window_cap: 100, window_target: 60, idle_secs: 1000 }
}

fn state(mailbox: &str, floor: u32, next: u32, touched: i64) -> MailboxState {
    MailboxState {
        mailbox: mailbox.into(),
        uid_validity: 1,
        uid_next: next,
        highest_modseq: None,
        exists_count: next - 1,
        floor_uid: floor,
        complete: true,
        unseen: None,
        synced_at: touched,
        reconciled_at: touched,
        touched_at: touched,
    }
}

fn rows(mailbox: &str, n: u32) -> Vec<MessageRow> {
    (1..=n).map(|u| row_from_remote(mailbox, &remote_row(u, false, false))).collect()
}

/// Whether an opened message is kept, without counting as a use of it.
async fn kept(s: &Store, uid: u32) -> bool {
    let rows = toasty::sql::query("SELECT uid FROM opened WHERE uid = ?1").bind(uid).exec(&mut s.db()).await.unwrap();
    !rows.is_empty()
}

fn message(body_len: usize) -> Message {
    Message { summary: Default::default(), to: String::new(), body: "x".repeat(body_len), thread: vec![] }
}

#[tokio::test]
async fn bodies_go_least_recently_used_first_until_the_budget_fits() {
    let (_d, s) = open().await;
    for uid in 1..=3 {
        assert!(s.save_message("INBOX", uid, None, &message(1000)).await.unwrap());
    }
    // 1 is the oldest, then 3, and 2 was used last.
    for (uid, t) in [(1, 10), (3, 20), (2, 30)] {
        toasty::sql::statement("UPDATE opened SET last_access = ?1 WHERE uid = ?2").bind(t as i64).bind(uid as u32).exec(&mut s.db()).await.unwrap();
    }
    let one = s.bodies_size().await.unwrap() / 3;

    run(&s, 100, Limits { body_budget: one * 2 + 10, ..limits() }).await.unwrap();
    assert!(!kept(&s, 1).await);
    assert!(kept(&s, 3).await && kept(&s, 2).await);

    run(&s, 100, Limits { body_budget: one + 10, ..limits() }).await.unwrap();
    assert!(!kept(&s, 3).await, "3 was used before 2");
    assert!(kept(&s, 2).await);
}

#[tokio::test]
async fn a_window_over_the_cap_shrinks_to_the_target_and_the_floor_follows() {
    let (_d, s) = open().await;
    s.commit_window(&rows("INBOX", 150), &[], &state("INBOX", 1, 151, 500), None).await.unwrap();

    run(&s, 600, limits()).await.unwrap();

    let st = s.state("INBOX").await.unwrap().unwrap();
    assert_eq!((st.floor_uid, st.complete), (91, false));
    assert_eq!(s.count_from("INBOX", 0).await.unwrap(), 60);
    // Within the cap: left alone.
    run(&s, 600, limits()).await.unwrap();
    assert_eq!(s.count_from("INBOX", 0).await.unwrap(), 60);
}

#[tokio::test]
async fn rows_below_the_floor_and_idle_mailboxes_are_dropped() {
    let (_d, s) = open().await;
    s.commit_window(&rows("INBOX", 30), &[], &state("INBOX", 20, 31, 1900), None).await.unwrap();
    s.commit_window(&rows("Old", 10), &[], &state("Old", 1, 11, 10), None).await.unwrap();

    run(&s, 2_000, limits()).await.unwrap();

    assert_eq!(s.count_from("INBOX", 0).await.unwrap(), 11, "only the window is kept");
    assert!(s.state("Old").await.unwrap().is_none(), "untouched for longer than the limit");
    assert_eq!(s.count_from("Old", 0).await.unwrap(), 0);
}
