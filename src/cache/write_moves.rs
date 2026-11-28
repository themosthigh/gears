//! Moves reach the saved rows only after the server agreed: the rows that
//! left a mailbox are deleted with their thread membership, the counts
//! follow, and the mailboxes that gained mail are marked stale.
//!
//! WARN: call this only AFTER the wrapped source succeeded, per id that the
//! report lists as done.

use std::collections::{BTreeMap, BTreeSet};

use super::models::MessageRow;
use super::store::Store;
use super::write_through::shifted;
use crate::mail::{ApplyReport, BulkAction, split_id};

/// Gmail's Inbox mailbox, where an archived message loses its label.
const INBOX: &str = "INBOX";

/// The mailbox an action puts messages in, when the report cannot say.
async fn target_of(store: &Store, action: &BulkAction) -> Option<String> {
    let id = match action {
        BulkAction::Archive => "all",
        BulkAction::Spam => "spam",
        BulkAction::Trash => "trash",
        BulkAction::NotSpam => "inbox",
        BulkAction::MoveTo(id) => id,
        _ => return None,
    };
    // NOTE: an Undo names a raw mailbox, which is its own target.
    match store.mailbox_of(id).await {
        Ok(Some(m)) => Some(m),
        _ => matches!(action, BulkAction::MoveTo(_)).then(|| id.to_string()),
    }
}

/// Rows that are gone after `report`, by mailbox.
async fn gone_rows(store: &Store, report: &ApplyReport, action: &BulkAction) -> anyhow::Result<BTreeMap<String, Vec<MessageRow>>> {
    // Trashing or deleting takes every label of the message with it.
    let takes_labels = matches!(action, BulkAction::Trash | BulkAction::Spam | BulkAction::DeleteForever);
    let mut gone: BTreeMap<(String, u32), MessageRow> = BTreeMap::new();

    for moved in &report.done {
        let Some((mailbox, uid)) = split_id(&moved.from) else { continue };
        let Some(row) = store.row(mailbox, uid).await? else { continue };

        // NOTE: an id the plan skipped (already in place) stays and loses nothing.
        let everywhere = takes_labels && !moved.stays;
        if let Some(msgid) = row.msgid {
            for copy in store.rows_with_msgid(msgid).await? {
                // Archiving inside All Mail drops the Inbox label, i.e. the Inbox copy.
                let label_gone = moved.stays && matches!(action, BulkAction::Archive) && copy.mailbox == INBOX;
                if everywhere || label_gone {
                    gone.insert((copy.mailbox.clone(), copy.uid), copy);
                }
            }
        }
        if !moved.stays {
            gone.insert((row.mailbox.clone(), row.uid), row);
        }
    }

    let mut by_mailbox: BTreeMap<String, Vec<MessageRow>> = BTreeMap::new();
    for ((mailbox, _), row) in gone {
        by_mailbox.entry(mailbox).or_default().push(row);
    }
    Ok(by_mailbox)
}

/// Deletes the rows that left, fixes thread and folder counts, and marks the
/// mailboxes that received mail stale. `me` is the account address (thread
/// participants say "me" for it).
pub async fn moved(store: &Store, report: &ApplyReport, action: &BulkAction, me: &str) -> anyhow::Result<()> {
    let gone = gone_rows(store, report, action).await?;
    let mut thrids = BTreeSet::new();

    for (mailbox, rows) in &gone {
        let uids: Vec<u32> = rows.iter().map(|r| r.uid).collect();
        store.remove_uids(mailbox, &uids).await?;
        store.remove_members(mailbox, &uids).await?;
        thrids.extend(rows.iter().filter_map(|r| r.thrid));

        // Rows outside the saved window are unknown here; the next STATUS corrects those.
        let unread = rows.iter().filter(|r| r.unread).count() as u32;
        let Some(state) = store.state(mailbox).await? else { continue };
        store.set_exists(mailbox, state.exists_count.saturating_sub(uids.len() as u32)).await?;
        if let Some(n) = state.unseen.map(|n| shifted(n, unread, false)) {
            store.set_unseen(mailbox, n).await?;
            store.set_folder_unread(mailbox, n).await?;
        }
    }

    // Threads keep the messages that are left; empty ones disappear.
    let thrids: Vec<i64> = thrids.into_iter().collect();
    store.refresh_threads(&thrids, me).await?;
    store.drop_orphan_threads().await?;

    let mut stale: BTreeSet<String> = report
        .done
        .iter()
        .filter(|m| m.to.as_ref() != Some(&m.from))
        .filter_map(|m| m.to.as_deref().and_then(split_id).map(|(mb, _)| mb.to_string()))
        .collect();
    stale.extend(target_of(store, action).await);
    for mailbox in stale {
        store.mark_stale(&mailbox).await?;
    }
    Ok(())
}
