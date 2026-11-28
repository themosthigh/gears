// DUMMY
//! The decisions of the sync, as pure functions of plain numbers so every
//! rule can be tested without a database or a server.

use std::collections::HashSet;

use crate::mail::{FlagSets, Filter, MailQuery};

/// Messages of the first chunk of a sync: the newest ones, what the user sees
/// first. A first sync fetches nothing else before it reports itself done.
pub const HEAD_CHUNK: usize = 100;
/// More new messages than this and only the newest are fetched; the rest
/// becomes backfill work below the window floor.
pub const GAP_MAX: usize = 500;
/// UIDs looked back over on the first sync of a mailbox.
pub const INITIAL_SPAN: u32 = 600;
/// A sync younger than this answers a normal request without asking the server.
pub const MAX_AGE_SECS: i64 = 30;
/// ...and this young for an explicit refresh.
pub const REFRESH_AGE_SECS: f64 = 2.0;
/// The window is compared with the server at least this often.
pub const RECONCILE_EVERY_SECS: i64 = 24 * 3600;

/// New UIDs to fetch, and whether the mailbox grew by more than we take.
#[derive(Debug, PartialEq, Eq)]
pub struct NewMail {
    /// Newest first, at most [`GAP_MAX`].
    pub fetch: Vec<u32>,
    pub gap: bool,
    /// New messages in all, fetched or not.
    pub total: usize,
}

/// The UIDs to fetch out of a `UID n:*` answer. The server returns the last
/// UID even when `n` is past the end, so everything below `stored_next` is dropped.
pub fn new_mail(found: &[u32], stored_next: u32) -> NewMail {
    let mut fetch: Vec<u32> = found.iter().copied().filter(|u| *u >= stored_next).collect();
    fetch.sort_unstable_by(|a, b| b.cmp(a));
    fetch.dedup();

    let (gap, total) = (fetch.len() > GAP_MAX, fetch.len());
    fetch.truncate(GAP_MAX);
    NewMail { fetch, gap, total }
}

/// Where the first sync of a mailbox starts searching; each retry looks
/// four times further back (sparse UIDs) until the start of the mailbox.
pub fn initial_from(uid_next: u32, attempt: u32) -> u32 {
    let span = INITIAL_SPAN.saturating_mul(4u32.saturating_pow(attempt));
    uid_next.saturating_sub(span).max(1)
}

/// The window floor to commit with a chunk. Everything from the floor up to
/// the new `uid_next` is cached after the commit, so while newer chunks are
/// still to come the floor is the chunk's own lowest UID; after the last one
/// it joins the older window (unless a gap cut it off).
pub fn floor_after(chunk_min: u32, last: bool, old_floor: Option<u32>, gap: bool) -> u32 {
    match old_floor {
        Some(f) if last && !gap => f.min(chunk_min),
        _ => chunk_min,
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct FlagDiff {
    pub unread_on: Vec<u32>,
    pub unread_off: Vec<u32>,
    pub starred_on: Vec<u32>,
    pub starred_off: Vec<u32>,
}

impl FlagDiff {
    pub fn is_empty(&self) -> bool {
        self.unread_on.is_empty() && self.unread_off.is_empty() && self.starred_on.is_empty() && self.starred_off.is_empty()
    }
}

/// Rows of the window whose flags differ from the server's.
/// `cached` is (uid, unread, starred).
pub fn flag_diff(cached: &[(u32, bool, bool)], server: &FlagSets, floor: u32) -> FlagDiff {
    let unseen: HashSet<u32> = server.unseen.iter().copied().collect();
    let flagged: HashSet<u32> = server.flagged.iter().copied().collect();
    let mut d = FlagDiff::default();

    for &(uid, unread, starred) in cached.iter().filter(|c| c.0 >= floor) {
        match (unread, unseen.contains(&uid)) {
            (false, true) => d.unread_on.push(uid),
            (true, false) => d.unread_off.push(uid),
            _ => {}
        }
        match (starred, flagged.contains(&uid)) {
            (false, true) => d.starred_on.push(uid),
            (true, false) => d.starred_off.push(uid),
            _ => {}
        }
    }
    d
}

/// Whether the window must be compared with the server's UID list: the
/// message count is not what the previous count plus the new mail explains
/// (something was expunged, or moved to another label), or it was never compared.
pub fn needs_reconcile(prev_exists: u32, added: usize, exists_now: u32, reconciled_at: i64, now: i64) -> bool {
    prev_exists as usize + added != exists_now as usize || now - reconciled_at > RECONCILE_EVERY_SECS
}

/// Cached UIDs the server no longer has.
pub fn expunged(cached: &[u32], server: &[u32]) -> Vec<u32> {
    let live: HashSet<u32> = server.iter().copied().collect();
    cached.iter().copied().filter(|u| !live.contains(u)).collect()
}

/// Server UIDs of the window that the cache lacks (should not happen; heals it).
pub fn missing(cached: &[u32], server: &[u32], floor: u32) -> Vec<u32> {
    let have: HashSet<u32> = cached.iter().copied().collect();
    let mut out: Vec<u32> = server.iter().copied().filter(|u| *u >= floor && !have.contains(u)).collect();
    out.sort_unstable_by(|a, b| b.cmp(a));
    out
}

pub fn is_fresh(synced_at: i64, now: i64) -> bool {
    synced_at > 0 && now - synced_at < MAX_AGE_SECS
}

/// What the window can answer, and what it takes to ask it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    /// Sidebar id of the mailbox whose window holds the rows.
    pub base: String,
    pub unread: Option<bool>,
    pub starred: Option<bool>,
    /// Only messages since this unix time ("Today").
    pub since: Option<i64>,
    /// The page may move the window floor: default queries of a real mailbox only.
    pub claims_window: bool,
}

/// `None` when the window cannot answer: free text goes to the server.
/// `midnight` is local midnight today, as unix seconds.
pub fn scope(view: &str, q: &MailQuery, midnight: i64) -> Option<Scope> {
    // NOTE: the virtual Archive view (All Mail minus the Inbox) is a Gmail
    // search the window cannot answer: the server does.
    if !q.text.trim().is_empty() || view == "archive" {
        return None;
    }
    let (unread, mut starred) = match q.filter {
        Filter::All => (None, None),
        Filter::Read => (Some(false), None),
        Filter::Unread => (Some(true), None),
        Filter::Starred => (None, Some(true)),
    };

    let (base, since, smart) = match view {
        "today" => ("all", Some(midnight), true),
        "starred" => {
            starred = Some(true);
            ("all", None, true)
        }
        other => (other, None, false),
    };
    let default = unread.is_none() && starred.is_none() && !smart;
    Some(Scope { base: base.to_string(), unread, starred, since, claims_window: default })
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
