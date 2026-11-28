// DUMMY
//! Patches the saved rows after the server accepted a change.
//!
//! WARN: call this only AFTER the wrapped source succeeded. The cache must
//! never show a change the server refused; the UI's optimistic copy is the
//! only place allowed to run ahead of the server (and it rolls back).

use std::collections::BTreeMap;

use super::repo_rows::Flag;
use super::store::Store;
use super::write_moves;
use crate::mail::{ApplyReport, BulkAction, split_id};

/// The column a flag action sets, and the value it gets.
// NOTE: the column is `unread`, so "mark read" stores `false`.
pub fn target(action: &BulkAction) -> Option<(Flag, bool)> {
    match action {
        BulkAction::MarkRead => Some((Flag::Unread, false)),
        BulkAction::MarkUnread => Some((Flag::Unread, true)),
        BulkAction::Star => Some((Flag::Starred, true)),
        BulkAction::Unstar => Some((Flag::Starred, false)),
        _ => None,
    }
}

/// The unread count after `changed` rows flipped to `unread`.
pub fn shifted(count: u32, changed: u32, unread: bool) -> u32 {
    if unread { count.saturating_add(changed) } else { count.saturating_sub(changed) }
}

/// Adds `changed` rows to (or takes them from) the unread counts of `mailbox`.
async fn adjust_unseen(store: &Store, mailbox: &str, changed: u32, unread: bool) -> anyhow::Result<()> {
    // NOTE: rows outside the saved window are unknown here; the next
    // STATUS refresh corrects the count for those.
    let unseen = store.state(mailbox).await?.and_then(|s| s.unseen);
    if let Some(n) = unseen.map(|n| shifted(n, changed, unread)) {
        store.set_unseen(mailbox, n).await?;
        store.set_folder_unread(mailbox, n).await?;
    }
    Ok(())
}

/// Patches the saved rows after the server accepted `report` for `action`:
/// flags change in place, anything else removes rows (see `write_moves`).
/// Only the ids the report lists as done are touched.
pub async fn applied(store: &Store, report: &ApplyReport, action: &BulkAction, me: &str) -> anyhow::Result<()> {
    if target(action).is_some() {
        let ids: Vec<String> = report.done.iter().map(|m| m.from.clone()).collect();
        return flags(store, &ids, action).await;
    }
    write_moves::moved(store, report, action, me).await
}

/// Applies a flag action to the saved rows and the unread counts. Other
/// actions are left alone (see [`applied`]).
pub async fn flags(store: &Store, ids: &[String], action: &BulkAction) -> anyhow::Result<()> {
    let Some((column, value)) = target(action) else { return Ok(()) };
    let unread_column = matches!(column, Flag::Unread);

    // UIDs only mean something inside one mailbox, so work mailbox by mailbox.
    let mut by_mailbox: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for (mailbox, uid) in ids.iter().filter_map(|id| split_id(id)) {
        by_mailbox.entry(mailbox).or_default().push(uid);
    }

    // Rows that really changed, to carry the change to their other-label copies.
    let mut changed_rows = Vec::new();
    for (mailbox, uids) in by_mailbox {
        // Only rows that really change count: marking a read row read is a no-op.
        let mut changed = Vec::new();
        for uid in uids {
            let Some(row) = store.row(mailbox, uid).await? else { continue };
            let now = if unread_column { row.unread } else { row.starred };
            if now != value {
                changed.push(uid);
                changed_rows.push(row);
            }
        }
        if changed.is_empty() {
            continue;
        }
        store.set_flags(mailbox, &changed, column, value).await?;
        if unread_column {
            adjust_unseen(store, mailbox, changed.len() as u32, value).await?;
        }
    }

    // NOTE: the same Gmail message listed under another label (matched by
    // X-GM-MSGID) shares its flags on the server; patch those copies too.
    for row in changed_rows {
        let Some(msgid) = row.msgid else { continue };
        for copy in store.rows_with_msgid(msgid).await? {
            let now = if unread_column { copy.unread } else { copy.starred };
            if (copy.mailbox.as_str(), copy.uid) == (row.mailbox.as_str(), row.uid) || now == value {
                continue;
            }
            store.set_flags(&copy.mailbox, &[copy.uid], column, value).await?;
            if unread_column {
                adjust_unseen(store, &copy.mailbox, 1, value).await?;
            }
        }
    }
    Ok(())
}
