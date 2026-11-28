// DUMMY
//! Gmail conversations (X-GM-THRID): counts and names for list rows, and
//! the ordered message list of the reader. Pure, so it is easy to test.

use std::collections::HashMap;

use super::raw::RawFetch;
use super::summary::participants;
use crate::mail::MessageSummary;

/// Most messages of a conversation the reader loads (the newest ones).
pub const MAX_THREAD: usize = 30;
/// Most threads of one page whose senders are looked up.
pub const MAX_SENDER_LOOKUPS: usize = 150;

/// UIDs whose sender is needed: the members of every conversation with
/// replies, oldest first, capped.
pub fn uids_to_name(members: &HashMap<u64, Vec<u32>>) -> Vec<u32> {
    let mut uids: Vec<u32> = members.values().filter(|m| m.len() > 1).flatten().copied().collect();
    uids.sort_unstable();
    uids.dedup();
    uids.truncate(MAX_SENDER_LOOKUPS);
    uids
}

/// Fills `thread_count` and `participants` of listed rows. `thrids[i]` is the
/// conversation of `rows[i]`; `members` lists each conversation's UIDs in All
/// Mail; `senders` maps a UID there to (display name, address).
pub fn apply(
    rows: &mut [MessageSummary],
    thrids: &[Option<u64>],
    members: &HashMap<u64, Vec<u32>>,
    senders: &HashMap<u32, (String, String)>,
    me: &str,
) {
    for (row, thrid) in rows.iter_mut().zip(thrids) {
        let Some(uids) = thrid.and_then(|t| members.get(&t)) else { continue };
        row.thread_count = uids.len().max(1);

        let named: Vec<(String, String)> = uids.iter().filter_map(|u| senders.get(u).cloned()).collect();
        if uids.len() > 1 && !named.is_empty() {
            row.participants = participants(&named, me);
        }
    }
}

/// A message of a conversation and the mailbox its UID belongs to.
pub type Member = (RawFetch, String);

/// Orders a conversation oldest first and returns the index of the opened
/// message (matched by Gmail id, since every label has its own UID).
pub fn order(mut members: Vec<Member>, opened: &RawFetch) -> (Vec<Member>, usize) {
    members.sort_by_key(|(m, _)| (m.internal.unwrap_or(0), m.uid));

    let at = members.iter().position(|(m, _)| m.msgid.is_some() && m.msgid == opened.msgid);
    // Without a Gmail id, the newest message stands in.
    (members.clone(), at.unwrap_or(members.len().saturating_sub(1)))
}

#[cfg(test)]
#[path = "threads_tests.rs"]
mod tests;
