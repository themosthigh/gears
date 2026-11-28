//! Pure: where each message goes for Archive, Spam, Trash and the rest.
//!
//! Gmail facts this relies on: INBOX and labels are views over All Mail, so
//! "archive" is leaving INBOX (a MOVE into All Mail, or dropping the Inbox
//! label while already in All Mail); copying out of All Mail adds a label and
//! never removes the message.

use std::collections::BTreeMap;

use super::super::folders::FolderMap;
use crate::mail::{BulkAction, MailError, split_id};

const INBOX: &str = "INBOX";

/// What happens to the messages of one mailbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// Out of the mailbox, into `to`.
    Move { to: String },
    /// Into `to` as well (adds a label); the original stays in All Mail.
    Copy { to: String },
    /// Remove the Inbox label of messages that stay in All Mail.
    DropInbox,
    /// Gone for good (only ever planned inside Trash and Spam).
    Delete,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveStep {
    /// Raw mailbox the UIDs belong to.
    pub from: String,
    /// Sorted, without duplicates.
    pub uids: Vec<u32>,
    pub op: Op,
}

/// Whether `action` is one this module plans.
pub fn is_move(action: &BulkAction) -> bool {
    !matches!(action, BulkAction::MarkRead | BulkAction::MarkUnread | BulkAction::Star | BulkAction::Unstar)
}

/// The op for messages that sit in `from`; `None` when they are there already.
fn op_for(from: &str, action: &BulkAction, map: &FolderMap) -> Result<Option<Op>, MailError> {
    let is_all = from == map.all_mail;
    let to_all = |from: &str| (from != map.all_mail).then(|| Op::Move { to: map.all_mail.clone() });

    Ok(match action {
        BulkAction::Archive if is_all => Some(Op::DropInbox),
        BulkAction::Archive => to_all(from),
        BulkAction::Spam => (from != map.spam).then(|| Op::Move { to: map.spam.clone() }),
        BulkAction::Trash => (from != map.trash).then(|| Op::Move { to: map.trash.clone() }),
        // NOTE: Not-spam only makes sense inside Spam.
        BulkAction::NotSpam if from == map.spam => Some(Op::Move { to: INBOX.into() }),
        // WARN: deleting for good is allowed in Trash and Spam only.
        BulkAction::DeleteForever if from == map.trash || from == map.spam => Some(Op::Delete),
        BulkAction::MoveTo(target) => {
            let to = map.target(target).ok_or(MailError::NotFound)?;
            // Moving "to All Mail" is archiving.
            if to == map.all_mail {
                return op_for(from, &BulkAction::Archive, map);
            }
            let adds_label_only = is_all && to != map.trash && to != map.spam;
            match () {
                _ if to == from => None,
                _ if adds_label_only => Some(Op::Copy { to }),
                _ => Some(Op::Move { to }),
            }
        }
        _ => return Err(MailError::Unsupported),
    })
}

/// One step per mailbox the ids touch, mailboxes in name order; mailboxes
/// whose messages are already where the action wants them get no step.
/// Flag actions are `Unsupported` here, and an id that is not `mailbox#uid`
/// is `NotFound`; either way nothing is planned.
pub fn plan_moves(ids: &[String], action: &BulkAction, map: &FolderMap) -> Result<Vec<MoveStep>, MailError> {
    if !is_move(action) {
        return Err(MailError::Unsupported);
    }

    let mut by_mailbox: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for id in ids {
        let (mailbox, uid) = split_id(id).ok_or(MailError::NotFound)?;
        by_mailbox.entry(mailbox).or_default().push(uid);
    }

    let mut steps = Vec::new();
    for (from, mut uids) in by_mailbox {
        uids.sort_unstable();
        uids.dedup();
        match op_for(from, action, map)? {
            Some(op) => steps.push(MoveStep { from: from.to_string(), uids, op }),
            None => continue,
        }
    }
    Ok(steps)
}
