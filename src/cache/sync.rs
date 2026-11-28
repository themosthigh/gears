// DUMMY
//! Stale-while-revalidate: bring one mailbox's window up to date.
//!
//! Window invariant: every server UID in `[floor_uid, uid_next)` has a row.
//! Each chunk of rows commits together with the floor it justifies, so a sync
//! that dies after any chunk leaves a smaller but still exact window, and the
//! next sync (or the backfill) carries on from there.

use std::time::{Duration, Instant};

use crate::auth::Account;
use crate::mail::MailboxSync;

use super::store::Store;
use super::lap::Lap;
use super::pacing::{SYNC_CHUNK, head_first_chunks};
use super::sync_init::{blank, initial_uids};
use super::sync_steps::{commit_chunk, fetch_chunk, reconcile, sync_flags};
use super::{now, plan};

/// The most the first page waits for a sync before answering from the saved
/// window (the sync itself carries on in the background).
pub const SYNC_TIMEOUT: Duration = Duration::from_secs(15);

/// How recent a finished sync must be to be reused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Freshness {
    /// A request for the first page: 30 seconds.
    Normal,
    /// The user asked to refresh: 2 seconds.
    Refresh,
}

/// Syncs `mailbox` unless a recent (or running) sync already did.
pub async fn light_sync(
    store: &Store,
    remote: &dyn MailboxSync,
    acct: &Account,
    mailbox: &str,
    fresh: Freshness,
) -> anyhow::Result<()> {
    let requested = Instant::now();
    let slot = store.locks.slot(mailbox);
    let mut flight = slot.lock().await;

    // Single flight: a sync that finished while this request waited covers it.
    let reuse = match (flight.finished, fresh) {
        (Some(done), _) if done >= requested => true,
        (Some(done), Freshness::Refresh) => done.elapsed() < Duration::from_secs_f64(plan::REFRESH_AGE_SECS),
        (Some(done), Freshness::Normal) => done.elapsed() < Duration::from_secs(plan::MAX_AGE_SECS as u64),
        (None, Freshness::Normal) => store.state(mailbox).await?.is_some_and(|s| plan::is_fresh(s.synced_at, now())),
        (None, Freshness::Refresh) => false,
    };
    if reuse {
        tracing::debug!(target: "gears::cache", reused = true, ms = super::ms(requested), "sync");
        return Ok(());
    }

    run(store, remote, acct, mailbox).await?;
    flight.finished = Some(Instant::now());
    tracing::debug!(target: "gears::cache", reused = false, ms = super::ms(requested), "sync");
    Ok(())
}

/// One sync. A mailbox seen for the first time fetches only its newest
/// [`plan::HEAD_CHUNK`] messages and reports itself done (`synced_at`) right
/// after them: the rest of the window is the backfill's job.
async fn run(store: &Store, remote: &dyn MailboxSync, acct: &Account, mailbox: &str) -> anyhow::Result<()> {
    let (at, began) = (now(), Instant::now());
    let mut lap = Lap::new("light_sync");
    // Remote commands this sync sent, for the log.
    let mut commands = 1;
    let rbox = remote.examine(acct, mailbox).await?;
    lap.stage("examine", 1);

    let mut prior = store.state(mailbox).await?;
    if prior.as_ref().is_some_and(|p| p.uid_validity != rbox.uid_validity) {
        // Every cached UID is meaningless now (RFC 3501 s2.3.1.1).
        store.purge_mailbox(mailbox).await?;
        prior = None;
    }
    let first = prior.is_none();
    let mut st = prior.clone().unwrap_or_else(|| blank(mailbox, &rbox, at));

    let (found, since) = match &prior {
        Some(p) => {
            commands += 1;
            (remote.uids_since(acct, mailbox, p.uid_next).await?, p.uid_next)
        }
        None => {
            let (found, from, searches) = initial_uids(remote, acct, mailbox, &rbox).await?;
            commands += searches;
            (found, from)
        }
    };
    let mut new = plan::new_mail(&found, since);
    if first {
        // Only what is on screen; everything older is backfill.
        new.fetch.truncate(plan::HEAD_CHUNK);
    }
    lap.stage("new uids", found.len());

    st.uid_next = st.uid_next.max(rbox.uid_next).max(new.fetch.first().map_or(0, |u| u + 1));
    st.exists_count = rbox.exists;
    st.highest_modseq = rbox.highest_modseq.map(|m| m as i64);
    st.touched_at = at;

    let chunks = head_first_chunks(&new.fetch, plan::HEAD_CHUNK, SYNC_CHUNK);
    for (i, uids) in chunks.iter().enumerate() {
        let chunk = fetch_chunk(remote, acct, mailbox, uids, true).await?;
        commands += 1;
        let chunk_min = *uids.last().expect("chunks are never empty");
        st.floor_uid = plan::floor_after(chunk_min, i + 1 == chunks.len(), prior.as_ref().map(|p| p.floor_uid), new.gap);

        // Until the whole sync is done nothing is known about what lies below the floor.
        st.complete = false;
        if first {
            // The head is all a first sync waits for: the page can be served now.
            st.complete = chunk.rows.len() as u32 >= rbox.exists;
            st.synced_at = now();
            st.reconciled_at = at;
        }

        // A gap leaves the old window cut off from the new rows: drop it with the first chunk.
        let trim = (new.gap && i == 0 && prior.is_some()).then_some(chunk_min);
        commit_chunk(store, &chunk.rows, &st, trim, &acct.email).await?;
        lap.stage("chunk", chunk.rows.len());
    }

    if first {
        if chunks.is_empty() {
            // Nothing to fetch: the (empty) window is `[uid_next, uid_next)`.
            st.floor_uid = st.uid_next;
            st.complete = rbox.exists == 0;
            st.synced_at = now();
            st.reconciled_at = at;
            store.save_state(&st).await?;
        }
        tracing::debug!(target: "gears::cache", ms = super::ms(began), rows = new.fetch.len(), commands, "head sync");
        return Ok(());
    }

    sync_flags(store, remote, acct, mailbox, st.floor_uid).await?;
    commands += 2;
    lap.stage("flags", 0);

    let due = prior.as_ref().is_some_and(|p| plan::needs_reconcile(p.exists_count, new.total, rbox.exists, p.reconciled_at, at));
    if due && !new.gap {
        if let Some(healed) = reconcile(store, remote, acct, &st).await? {
            commit_chunk(store, &healed.rows, &st, None, &acct.email).await?;
        }
        st.reconciled_at = at;
        commands += 2;
        lap.stage("reconcile", 0);
    } else if new.gap {
        st.reconciled_at = at;
    }

    // STATUS answers for the whole mailbox, which the window flags cannot.
    let unseen = remote.unseen(acct, mailbox).await.ok();
    commands += 1;
    st.unseen = unseen;
    lap.stage("unseen", usize::from(unseen.is_some()));
    if let Some(n) = unseen {
        store.set_folder_unread(mailbox, n).await?;
    }

    // Nothing exists below the floor when the window holds every message.
    st.complete = store.count_from(mailbox, st.floor_uid).await? >= rbox.exists;
    st.synced_at = now();
    store.save_state(&st).await?;
    lap.stage("saved", 1);
    tracing::debug!(target: "gears::cache", ms = super::ms(began), rows = new.fetch.len(), commands, "sync");
    Ok(())
}
