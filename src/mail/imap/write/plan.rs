// DUMMY
//! Pure: which flag changes a `BulkAction` means, per mailbox.

use std::collections::BTreeMap;

use crate::mail::{BulkAction, MailError, split_id};

/// An IMAP system flag this client sets or clears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    Seen,
    Flagged,
}

impl Flag {
    /// The flag as the server spells it.
    pub const fn atom(self) -> &'static str {
        match self {
            Flag::Seen => "\\Seen",
            Flag::Flagged => "\\Flagged",
        }
    }
}

/// One change to apply to some messages of one mailbox.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// Raw mailbox name, as the server wants it back.
    pub mailbox: String,
    /// Sorted, without duplicates.
    pub uids: Vec<u32>,
    pub flag: Flag,
    /// `true` sets the flag, `false` clears it.
    pub add: bool,
}

/// The flag change an action stands for; `None` for every other action.
// NOTE: "mark read" SETS \Seen while "mark unread" clears it.
pub fn change(action: &BulkAction) -> Option<(Flag, bool)> {
    match action {
        BulkAction::MarkRead => Some((Flag::Seen, true)),
        BulkAction::MarkUnread => Some((Flag::Seen, false)),
        BulkAction::Star => Some((Flag::Flagged, true)),
        BulkAction::Unstar => Some((Flag::Flagged, false)),
        _ => None,
    }
}

/// One step per mailbox the ids touch, mailboxes in name order.
///
/// Anything but a flag action is `Unsupported` (even with no ids, so a caller
/// learns early), and an id that is not `mailbox#uid` is `NotFound`; either
/// way nothing is planned, so a bad batch never half-applies.
pub fn plan(ids: &[String], action: &BulkAction) -> Result<Vec<Step>, MailError> {
    let (flag, add) = change(action).ok_or(MailError::Unsupported)?;

    let mut by_mailbox: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for id in ids {
        let (mailbox, uid) = split_id(id).ok_or(MailError::NotFound)?;
        by_mailbox.entry(mailbox).or_default().push(uid);
    }

    Ok(by_mailbox
        .into_iter()
        .map(|(mailbox, mut uids)| {
            uids.sort_unstable();
            uids.dedup();
            Step { mailbox: mailbox.to_string(), uids, flag, add }
        })
        .collect())
}
