// DUMMY
//! `cargo test --release bench_50k -- --ignored --nocapture`: timings of the
//! hot paths at 50 000 generated messages. Not part of the normal run.

use std::time::Instant;

use super::convert::row_from_remote;
use super::models::{MailboxState, MessageRow};
use super::repo_rows::PageQuery;
use super::sql::{columns, text};
use super::testing::remote_row;
use super::{Store, paths};

const ROWS: u32 = 50_000;
const EMAIL: &str = "bench@example.com";

fn state(next: u32) -> MailboxState {
    MailboxState {
        mailbox: "INBOX".into(),
        uid_validity: 1,
        uid_next: next,
        highest_modseq: None,
        exists_count: next - 1,
        floor_uid: 1,
        complete: true,
        unseen: None,
        synced_at: 1,
        reconciled_at: 1,
        touched_at: 1,
    }
}

fn p95(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[(v.len() * 95 / 100).min(v.len() - 1)]
}

async fn plan(s: &Store, sql: &str) -> String {
    let rows = toasty::sql::query(format!("EXPLAIN QUERY PLAN {sql}")).exec(&mut s.db()).await.unwrap();
    rows.iter().map(|r| text(&columns(r)[3])).collect::<Vec<_>>().join(" | ")
}

#[tokio::test]
#[ignore = "benchmark: run in release mode with --ignored --nocapture"]
async fn bench_50k() {
    let dir = tempfile::tempdir().unwrap();
    let path = paths::db_path(dir.path(), EMAIL);
    let store = Store::open(&path, EMAIL).await.unwrap();

    // Fill with chunks of 500, as the sync does, timing each.
    let mut chunk_ms = Vec::new();
    for start in (1..=ROWS).step_by(500) {
        let rows: Vec<MessageRow> =
            (start..(start + 500).min(ROWS + 1)).map(|u| row_from_remote("INBOX", &remote_row(u, u % 3 == 0, u % 17 == 0))).collect();
        let t = Instant::now();
        store.commit_window(&rows, &[], &state(ROWS + 1), None).await.unwrap();
        chunk_ms.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    println!("500-row chunk upsert: p95 {:.1} ms, mean {:.1} ms", p95(chunk_ms.clone()), chunk_ms.iter().sum::<f64>() / chunk_ms.len() as f64);
    drop(store);

    let t = Instant::now();
    let store = Store::open(&path, EMAIL).await.unwrap();
    println!("open of a {} row database: {:.1} ms", ROWS, t.elapsed().as_secs_f64() * 1000.0);

    for (name, q) in [
        ("all", PageQuery { limit: 30, ..Default::default() }),
        ("unread", PageQuery { limit: 30, unread: Some(true), ..Default::default() }),
        ("starred", PageQuery { limit: 30, starred: Some(true), ..Default::default() }),
    ] {
        let mut ms = Vec::new();
        for i in 0..200u32 {
            let q = PageQuery { before: Some(ROWS - i * 100), ..q.clone() };
            let t = Instant::now();
            let rows = store.page("INBOX", &q).await.unwrap();
            ms.push(t.elapsed().as_secs_f64() * 1000.0);
            assert!(!rows.is_empty());
        }
        println!("first 30 rows, {name}: p95 {:.2} ms", p95(ms));
    }

    let t = Instant::now();
    let _ = store.state("INBOX").await.unwrap();
    let _ = store.page("INBOX", &PageQuery { limit: 30, ..Default::default() }).await.unwrap();
    println!("state + first page (cold): {:.2} ms", t.elapsed().as_secs_f64() * 1000.0);

    let w = "WHERE mailbox = 'INBOX' AND";
    println!("plan unread:  {}", plan(&store, &format!("SELECT uid FROM messages {w} unread = 1 ORDER BY uid DESC LIMIT 30")).await);
    println!("plan starred: {}", plan(&store, &format!("SELECT uid FROM messages {w} starred = 1 ORDER BY uid DESC LIMIT 30")).await);
    println!("plan thread:  {}", plan(&store, "SELECT uid FROM messages WHERE thrid = 1234").await);
    println!("plan newest:  {}", plan(&store, &format!("SELECT uid FROM messages {w} uid < 40000 ORDER BY uid DESC LIMIT 30")).await);
}
