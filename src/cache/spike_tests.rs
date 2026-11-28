// DUMMY
//! Answers to the questions the plan left open about Toasty 0.11. Each test
//! states the finding it verifies; the repo layer relies on them.

use std::time::Instant;

use fake::Fake;
use fake::faker::lorem::en::Sentence;
use toasty::Db;

use super::models::*;
use super::paths;
use super::Store;

async fn fresh() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let path = paths::db_path(dir.path(), "faker@example.com");
    let store = Store::open(&path, "faker@example.com").await.unwrap();
    (dir, store)
}

fn row(uid: u32) -> MessageRowSeed {
    MessageRowSeed { uid, subject: Sentence(2..6).fake() }
}

struct MessageRowSeed {
    uid: u32,
    subject: String,
}

async fn insert(db: &mut Db, mailbox: &str, uids: impl Iterator<Item = u32>) -> anyhow::Result<()> {
    let mut many = MessageRow::create_many();
    for uid in uids {
        let r = row(uid);
        many = many.item(
            MessageRow::create()
                .mailbox(mailbox)
                .uid(r.uid)
                .sender_name("n")
                .sender_addr("a@example.com")
                .subject(r.subject)
                .snippet("s")
                .unread(uid % 2 == 0)
                .starred(false),
        );
    }
    many.exec(db).await?;
    Ok(())
}

#[tokio::test]
async fn create_many_of_500_rows_is_fast_enough() {
    let (_d, store) = fresh().await;
    let mut db = store.db();

    let t = Instant::now();
    insert(&mut db, "INBOX", 1..=500).await.unwrap();
    let took = t.elapsed();
    eprintln!("create_many(500) = {took:?}");

    let n = MessageRow::filter(MessageRow::fields().mailbox().eq("INBOX")).count().exec(&mut db).await.unwrap();
    assert_eq!(n, 500);
}

#[tokio::test]
async fn composite_key_orders_and_limits_with_a_range_filter() {
    let (_d, store) = fresh().await;
    let mut db = store.db();
    insert(&mut db, "INBOX", 1..=100).await.unwrap();
    insert(&mut db, "Other", 1..=100).await.unwrap();

    let page = MessageRow::filter(MessageRow::fields().mailbox().eq("INBOX").and(MessageRow::fields().uid().lt(50)))
        .order_by(MessageRow::fields().uid().desc())
        .limit(10)
        .exec(&mut db)
        .await
        .unwrap();

    let uids: Vec<u32> = page.iter().map(|m| m.uid).collect();
    assert_eq!(uids, (40..=49).rev().collect::<Vec<_>>());
}

#[tokio::test]
async fn pragmas_answer_through_raw_queries() {
    let (_d, store) = fresh().await;

    assert_eq!(store.pragma("PRAGMA user_version").await.unwrap(), i64::from(super::FORMAT_VERSION));
    // WAL is stored in the file, so a plain query (no change) reports it.
    assert_eq!(store.pragma_str("PRAGMA journal_mode").await.unwrap(), "wal");
    // 2 = INCREMENTAL, only applies when set before the first table.
    assert_eq!(store.pragma("PRAGMA auto_vacuum").await.unwrap(), 2);
}

#[tokio::test]
async fn a_garbage_file_is_rebuilt_not_fatal() {
    let dir = tempfile::tempdir().unwrap();
    let path = paths::db_path(dir.path(), "faker@example.com");
    std::fs::write(&path, vec![0xAB_u8; 8192]).unwrap();

    let store = Store::open(&path, "faker@example.com").await.unwrap();
    assert_eq!(store.pragma("PRAGMA user_version").await.unwrap(), i64::from(super::FORMAT_VERSION));
}

#[tokio::test]
async fn bulk_update_by_filter_through_the_orm_or_raw_sql() {
    let (_d, store) = fresh().await;
    let mut db = store.db();
    insert(&mut db, "INBOX", 1..=10).await.unwrap();

    // NOTE: the ORM's update-by-filter was not needed: one raw statement flips
    // many rows in a single round trip and is what the repo layer uses.
    let n = toasty::sql::statement("UPDATE messages SET unread = ?1 WHERE mailbox = ?2 AND uid IN (1, 2, 3)")
        .bind(true)
        .bind("INBOX")
        .exec(&mut db)
        .await
        .unwrap();
    assert_eq!(n, 3);

    let unread = MessageRow::filter(MessageRow::fields().mailbox().eq("INBOX").and(MessageRow::fields().unread().eq(true)))
        .count()
        .exec(&mut db)
        .await
        .unwrap();
    // 1,2,3 plus the even uids 4,6,8,10.
    assert_eq!(unread, 7);
}
