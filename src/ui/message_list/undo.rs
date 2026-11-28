//! Exact Undo of a move, and the partial rollback after a refusal. All pure.
//!
//! NOTE: UIDs change after a move, so an Undo never reuses the ids the user
//! acted on. It starts from the report's mapping (`Moved::to`, from COPYUID or
//! the server-side Message-ID search) and puts each message back where IT came
//! from, which the id of the origin row tells.

use std::collections::{BTreeMap, HashSet};

use super::actions::Undo;
use crate::mail::{BulkAction, Moved, split_id};

/// One call to the source that reverses part of a change.
#[derive(Clone, Debug, PartialEq)]
pub struct Reversal {
    pub action: BulkAction,
    /// The ids as they are NOW (after the move).
    pub ids: Vec<String>,
}

/// Where a message that came from `origin` (a raw mailbox) goes back to.
fn back_to(action: &BulkAction, view: &str, origin: &str) -> String {
    // "all", "today" and "starred" list All Mail: Archive there only took the
    // Inbox label off, anything else left All Mail for Trash or Spam.
    match (matches!(view, "all" | "today" | "starred"), action) {
        (true, BulkAction::Archive) => "inbox".into(),
        (true, _) => "all".into(),
        (false, _) => origin.to_string(),
    }
}

/// The calls that undo `action` (done in `view`) for the ids the server accepted.
pub fn reversals(action: &BulkAction, view: &str, done: &[Moved]) -> Vec<Reversal> {
    // Where each message is now; the old id when the server could not say.
    let now = |m: &Moved| m.to.clone().unwrap_or_else(|| m.from.clone());

    if matches!(action, BulkAction::NotSpam) {
        let ids: Vec<String> = done.iter().map(now).collect();
        return if ids.is_empty() { vec![] } else { vec![Reversal { action: BulkAction::Spam, ids }] };
    }
    if !matches!(action, BulkAction::Archive | BulkAction::Spam | BulkAction::Trash | BulkAction::MoveTo(_)) {
        return vec![];
    }

    let mut by_target: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for m in done {
        let Some((origin, _)) = split_id(&m.from) else { continue };
        by_target.entry(back_to(action, view, origin)).or_default().push(now(m));
    }
    by_target.into_iter().map(|(to, ids)| Reversal { action: BulkAction::MoveTo(to), ids }).collect()
}

impl Undo {
    /// Takes the rows of `failed` ids out of this record, leaving the rest
    /// (what the server did accept). The returned record rolls back only those.
    pub fn take_failed(&mut self, failed: &HashSet<String>) -> Undo {
        let (bad, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.removed).into_iter().partition(|(_, m)| failed.contains(&m.id));
        self.removed = keep;

        let (bad_flags, keep_flags): (Vec<_>, Vec<_>) = std::mem::take(&mut self.flags).into_iter().partition(|(id, _, _)| failed.contains(id));
        self.flags = keep_flags;
        Undo { removed: bad, flags: bad_flags }
    }
}

#[cfg(test)]
#[path = "undo_tests.rs"]
mod tests;
