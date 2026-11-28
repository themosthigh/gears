// DUMMY
//! Extends a mailbox's window downwards, a few messages at a time.
//!
//! No second IMAP session exists, so the task shares the account's one session
//! politely: the mailbox lock released between chunks, every chunk waiting for
//! the foreground, and a size that follows the measured speed so that one
//! chunk never occupies the session for much longer than `TARGET_CHUNK`.
//! Rows come without snippets (see `snippets.rs`).

use std::time::{Duration, Instant};

use crate::auth::Account;
use crate::mail::MailboxSync;

use super::pacing::{BACKFILL_START, next_chunk};
use super::store::Store;
use super::sync_steps::{commit_chunk, fetch_chunk, refresh_unseen};
use super::{WINDOW_TARGET, ms, now};

/// Pause between chunks while a foreground request is being served (otherwise none).
pub const PACE: Duration = Duration::from_millis(200);

/// Runs to completion (or the first error). Public for the tests.
///
/// WARN: the mailbox lock and the writer lock are only held for the commit,
/// never across a network call, and every network call waits for the
/// foreground first (see `gate.rs`).
pub async fn run(store: &Store, remote: &dyn MailboxSync, acct: &Account, mailbox: &str, pace: Duration) -> anyhow::Result<()> {
    let Some(start) = store.state(mailbox).await? else { return Ok(()) };
    store.gate.yield_to_foreground().await;
    // A first sync leaves the unread count to here: it is not needed for the first page.
    if start.unseen.is_none() {
        refresh_unseen(store, remote, acct, mailbox).await?;
    }
    if start.complete {
        return Ok(());
    }
    // One listing of the mailbox; the chunks below walk it newest first.
    let all = remote.all_uids(acct, mailbox).await?;
    let (began, mut size, mut total) = (Instant::now(), BACKFILL_START, 0);

    loop {
        if store.cancel.is_cancelled() {
            return Ok(());
        }
        store.gate.yield_to_foreground().await;

        // Plan without any lock: a sync may move the floor meanwhile, which the commit checks.
        // A purge or a sync of a renumbered mailbox makes the listing useless.
        let Some(planned) = store.state(mailbox).await?.filter(|s| s.uid_validity == start.uid_validity) else { return Ok(()) };
        let held = store.count_from(mailbox, planned.floor_uid).await? as usize;
        let wanted = size.min(WINDOW_TARGET.saturating_sub(held));
        let below: Vec<u32> = all.iter().copied().filter(|u| *u < planned.floor_uid).take(wanted).collect();

        if below.is_empty() || held >= WINDOW_TARGET {
            let slot = store.locks.slot(mailbox);
            let _flight = slot.lock().await;
            let current = store.state(mailbox).await?.filter(|s| s.uid_validity == start.uid_validity);
            if let Some(mut st) = current.filter(|s| below.is_empty() && !s.complete) {
                st.complete = true;
                store.save_state(&st).await?;
            }
            tracing::debug!(target: "gears::cache", rows = total, ms = ms(began), "backfill finished");
            return Ok(());
        }

        let lap = Instant::now();
        let chunk = fetch_chunk(remote, acct, mailbox, &below, false).await?;

        let slot = store.locks.slot(mailbox);
        let _flight = slot.lock().await;
        let Some(mut st) = store.state(mailbox).await?.filter(|s| s.uid_validity == start.uid_validity) else { return Ok(()) };
        if st.floor_uid != planned.floor_uid {
            // A sync moved the window while this chunk was in flight: plan again.
            continue;
        }

        // Everything from the lowest UID of this chunk up is cached now.
        let old_floor = st.floor_uid;
        st.floor_uid = *below.last().expect("not empty");
        st.touched_at = now();
        commit_chunk(store, &chunk.rows, &st, None, &acct.email).await?;

        // Rows the server answered for pages below the old floor may linger
        // in this range after an expunge; the range must hold exactly `below`.
        let stray: Vec<u32> = store.uids_from(mailbox, st.floor_uid).await?.into_iter().filter(|u| *u < old_floor && !below.contains(u)).collect();
        if !stray.is_empty() {
            store.remove_uids(mailbox, &stray).await?;
        }
        drop(_flight);

        // The speed of this chunk decides the size of the next one.
        let took = lap.elapsed();
        total += chunk.rows.len();
        tracing::debug!(
            target: "gears::cache", rows = chunk.rows.len(), ms = ms(lap), ms_per_row = ms(lap) / chunk.rows.len().max(1) as u64,
            commands = 1, next_size = next_chunk(size, took, chunk.rows.len()), "backfill chunk"
        );
        size = next_chunk(size, took, chunk.rows.len());

        // Nothing waits for the pause unless the user is looking at something.
        if store.gate.busy() {
            tokio::time::sleep(pace).await;
        }
    }
}
