// DUMMY
//! The membership index: one cheap `UID FETCH lo:hi (UID X-GM-THRID)` per few
//! thousand UIDs of All Mail gives every conversation's real size, instead of
//! one search per conversation.
//!
//! Coverage is `[floor, next)` of UIDs and only grows: the first build walks
//! down from the newest UIDs, later runs add what arrived above `next`. An
//! index of another UIDVALIDITY is dropped. Thread rows turn exact once the
//! coverage reaches UID 1, and expunged messages leave through a UID set
//! comparison. Chunked, and every chunk waits for the foreground (`gate.rs`).

use std::collections::HashSet;
use std::time::Instant;

use crate::auth::Account;
use crate::mail::{MailError, MailboxSync, Member};

use super::convert::to_db_id;
use super::models::MemberIndex;
use super::store::Store;
use super::{ms, now};

/// UIDs asked for by one command. All Mail is dense, so this is about as many messages.
pub const SPAN: u32 = 5000;
/// The index is compared with the server's whole UID list at least this often.
const RECONCILE_EVERY: i64 = 24 * 3600;

/// Name of the All Mail mailbox, where conversations are whole.
async fn all_mail(remote: &dyn MailboxSync, acct: &Account) -> Result<Option<String>, MailError> {
    Ok(remote.mailboxes(acct).await?.into_iter().find(|(id, _)| id == "all").map(|(_, m)| m))
}

/// What one pull of the index did.
struct Pull {
    /// Threads of the entries, as stored.
    thrids: Vec<i64>,
    /// An answer without a single Gmail thread: not a Gmail server.
    no_threads: bool,
}

/// Fetches `lo..=hi`, commits it with the coverage it justifies, and notes the UIDs seen.
async fn pull(store: &Store, remote: &dyn MailboxSync, acct: &Account, idx: &mut MemberIndex, lo: u32, hi: u32, seen: &mut HashSet<u32>) -> anyhow::Result<Pull> {
    store.gate.yield_to_foreground().await;
    let began = Instant::now();
    let found: Vec<Member> = remote.members(acct, &idx.mailbox, lo, hi).await?;

    let entries: Vec<(u32, i64)> = found.iter().filter(|m| (lo..=hi).contains(&m.uid)).filter_map(|m| m.thrid.map(|t| (m.uid, to_db_id(t)))).collect();
    seen.extend(found.iter().map(|m| m.uid));
    if entries.is_empty() && !found.is_empty() {
        return Ok(Pull { thrids: vec![], no_threads: true });
    }

    idx.floor = idx.floor.min(lo);
    idx.next = idx.next.max(hi + 1);
    store.commit_members(&entries, idx).await?;

    tracing::debug!(target: "gears::cache", ms = ms(began), rows = entries.len(), commands = 1, "index chunk");
    let mut thrids: Vec<i64> = entries.iter().map(|e| e.1).collect();
    thrids.sort_unstable();
    thrids.dedup();
    Ok(Pull { thrids, no_threads: false })
}

/// Brings the index of All Mail up to date and the thread rows with it.
pub async fn run(store: &Store, remote: &dyn MailboxSync, acct: &Account) -> anyhow::Result<()> {
    let began = Instant::now();
    let Some(mailbox) = all_mail(remote, acct).await? else { return Ok(()) };
    store.gate.yield_to_foreground().await;
    let rbox = remote.examine(acct, &mailbox).await?;

    let stored = store.member_index(&mailbox).await?;
    if stored.as_ref().is_some_and(|i| i.uid_validity != rbox.uid_validity) {
        // UIDs were renumbered: nothing indexed means anything now.
        store.purge_members(&mailbox).await?;
    }
    let mut idx = stored
        .filter(|i| i.uid_validity == rbox.uid_validity)
        .unwrap_or(MemberIndex { mailbox: mailbox.clone(), uid_validity: rbox.uid_validity, floor: rbox.uid_next, next: rbox.uid_next, reconciled_at: 0 });
    let was_complete = idx.floor <= 1;

    let mut touched: Vec<i64> = Vec::new();
    let mut seen = HashSet::new();
    let mut commands = 1;

    // What arrived since the last run, oldest first (the coverage stays contiguous).
    let mut lo = idx.next;
    while lo < rbox.uid_next && !store.cancel.is_cancelled() {
        let hi = (lo + SPAN - 1).min(rbox.uid_next - 1);
        let p = pull(store, remote, acct, &mut idx, lo, hi, &mut seen).await?;
        touched.extend(p.thrids);
        commands += 1;
        lo = hi + 1;
    }

    // The older part, newest first, until UID 1.
    while idx.floor > 1 && !store.cancel.is_cancelled() {
        let hi = idx.floor - 1;
        let p = pull(store, remote, acct, &mut idx, hi.saturating_sub(SPAN - 1).max(1), hi, &mut seen).await?;
        if p.no_threads {
            return Ok(());
        }
        commands += 1;
    }

    // Messages gone from the server leave through a comparison of UID sets: when
    // the count is off, or a day has passed since the last one.
    let when = now();
    let complete = idx.floor <= 1;
    let just_built = complete && !was_complete;
    let off = store.member_uids(&mailbox).await?.len() as u32 != rbox.exists;
    let stale = when - idx.reconciled_at > RECONCILE_EVERY;

    let compare = complete && ((off && when - idx.reconciled_at > 60) || (stale && !just_built));
    if compare {
        commands += reconcile(store, remote, acct, &mut idx, rbox.uid_next).await?;
    }
    if compare || (just_built && !off) {
        idx.reconciled_at = when;
        store.save_member_index(&idx).await?;
    }

    // Exact sizes need the whole index: when it just completed every cached thread is recomputed.
    let thrids = if complete && !was_complete { store.cached_thrids(None).await? } else { store.cached_thrids(Some(&touched)).await? };
    let rows = store.refresh_threads(&thrids, &acct.email).await?;

    tracing::debug!(target: "gears::cache", ms = ms(began), rows, commands, complete, "membership index");
    Ok(())
}

/// Walks the whole mailbox again and drops the index entries whose UIDs the
/// server no longer lists (expunged, or moved out of All Mail). Returns the commands used.
async fn reconcile(store: &Store, remote: &dyn MailboxSync, acct: &Account, idx: &mut MemberIndex, uid_next: u32) -> anyhow::Result<usize> {
    let (mut seen, mut commands, mut hi) = (HashSet::new(), 0, uid_next.saturating_sub(1));
    while hi >= 1 && !store.cancel.is_cancelled() {
        let lo = hi.saturating_sub(SPAN - 1).max(1);
        pull(store, remote, acct, idx, lo, hi, &mut seen).await?;
        commands += 1;
        hi = lo.saturating_sub(1);
    }
    let gone: Vec<u32> = store.member_uids(&idx.mailbox).await?.into_iter().filter(|u| !seen.contains(u)).collect();
    if !gone.is_empty() {
        store.remove_members(&idx.mailbox, &gone).await?;
    }
    tracing::debug!(target: "gears::cache", gone = gone.len(), commands, "index reconciled");
    Ok(commands)
}

