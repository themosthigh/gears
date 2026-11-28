// DUMMY
//! Keeps the cache inside its budgets: opened bodies by least recent use,
//! summaries per mailbox, and mailboxes nobody has looked at for months.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use super::models::MailboxState;
use super::repo_state::put_state;
use super::sql::{columns, int};
use super::store::Store;
use super::{BODY_BUDGET, WINDOW_CAP, WINDOW_TARGET, now};

/// A mailbox untouched this long is dropped (it is fetched again if reopened).
const IDLE_SECS: i64 = 90 * 24 * 3600;

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub body_budget: u64,
    pub window_cap: usize,
    pub window_target: usize,
    pub idle_secs: i64,
}

impl Limits {
    pub const STANDARD: Limits =
        Limits { body_budget: BODY_BUDGET, window_cap: WINDOW_CAP, window_target: WINDOW_TARGET, idle_secs: IDLE_SECS };
}

/// Runs once per store and process, in the background.
pub fn spawn_once(store: Arc<Store>) {
    if store.evicted.swap(true, Ordering::SeqCst) {
        return;
    }
    tokio::spawn(async move {
        if let Err(e) = run(&store, now(), Limits::STANDARD).await {
            tracing::warn!(error = %e, "eviction failed");
        }
    });
}

pub async fn run(store: &Store, at: i64, limits: Limits) -> anyhow::Result<()> {
    evict_bodies(store, limits.body_budget).await?;

    for st in store.states().await? {
        if at - st.touched_at > limits.idle_secs {
            store.purge_mailbox(&st.mailbox).await?;
        } else {
            trim_window(store, st, limits).await?;
        }
    }

    {
        let _w = store.writer.lock().await;
        toasty::sql::statement("DELETE FROM threads WHERE thrid NOT IN (SELECT thrid FROM messages WHERE thrid IS NOT NULL)")
            .exec(&mut store.db())
            .await?;
        // Hands the freed pages back to the file (auto_vacuum is INCREMENTAL).
        toasty::sql::query("PRAGMA incremental_vacuum").exec(&mut store.db()).await?;
    }
    Ok(())
}

/// Drops the least recently used bodies until the rest fits the budget.
async fn evict_bodies(store: &Store, budget: u64) -> anyhow::Result<()> {
    let rows = toasty::sql::query("SELECT mailbox, uid, size FROM opened ORDER BY last_access ASC, uid ASC")
        .exec(&mut store.db())
        .await?;
    let mut total: u64 = rows.iter().map(|r| int(&columns(r)[2]) as u64).sum();

    let _w = store.writer.lock().await;
    for r in &rows {
        if total <= budget {
            break;
        }
        let c = columns(r);
        toasty::sql::statement("DELETE FROM opened WHERE mailbox = ?1 AND uid = ?2")
            .bind(super::sql::text(&c[0]))
            .bind(int(&c[1]) as u32)
            .exec(&mut store.db())
            .await?;
        total -= int(&c[2]) as u64;
    }
    Ok(())
}

/// Over the hard cap, the oldest rows go until the target is left and the
/// floor moves up with them; rows below the floor are never served, so they go too.
async fn trim_window(store: &Store, mut st: MailboxState, limits: Limits) -> anyhow::Result<()> {
    let slot = store.locks.slot(&st.mailbox);
    let _flight = slot.lock().await;

    let count = store.count_from(&st.mailbox, st.floor_uid).await? as usize;
    if count > limits.window_cap {
        let rows = toasty::sql::query("SELECT uid FROM messages WHERE mailbox = ?1 AND uid >= ?2 ORDER BY uid DESC LIMIT 1 OFFSET ?3")
            .bind(st.mailbox.clone())
            .bind(st.floor_uid)
            .bind((limits.window_target.max(1) - 1) as i64)
            .exec(&mut store.db())
            .await?;
        if let Some(r) = rows.first() {
            st.floor_uid = int(&columns(r)[0]) as u32;
            st.complete = false;
        }
    }

    let _w = store.writer.lock().await;
    let mut db = store.db();
    let mut tx = db.transaction().await?;
    put_state(&mut tx, &st).await?;
    for table in ["messages", "opened"] {
        toasty::sql::statement(format!("DELETE FROM {table} WHERE mailbox = ?1 AND uid < ?2"))
            .bind(st.mailbox.clone())
            .bind(st.floor_uid)
            .exec(&mut tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}
