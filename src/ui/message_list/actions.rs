// DUMMY
//! What the user can do to rows, which actions apply in which view, and the
//! optimistic local change with its undo. All pure.

use std::collections::HashSet;

use crate::mail::{BulkAction, Folder, MessageSummary};

/// A button or menu entry. Contextual ones resolve to a [`BulkAction`] with
/// [`resolve`] so the toolbar and the context menu share one implementation.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Archive,
    Spam,
    Delete,
    Read,
    Unread,
    Star,
    Move(String),
}

/// Which entries make sense for a set of rows in a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Available {
    pub archive: bool,
    pub spam: bool,
    pub not_spam: bool,
    pub delete_forever: bool,
    pub mark_read: bool,
    pub mark_unread: bool,
    /// "Add star" when true, "Remove star" otherwise.
    pub add_star: bool,
}

pub fn available(view: &str, rows: &[&MessageSummary]) -> Available {
    // Gmail offers "Mark as read" while any selected row is unread.
    let any_unread = rows.iter().any(|m| m.unread);
    Available {
        archive: view != "archive",
        spam: view != "spam",
        not_spam: view == "spam",
        delete_forever: view == "trash",
        mark_read: any_unread,
        mark_unread: !any_unread,
        add_star: rows.iter().any(|m| !m.starred),
    }
}

pub fn resolve(act: &Act, view: &str, rows: &[&MessageSummary]) -> BulkAction {
    let av = available(view, rows);
    match act {
        Act::Archive => BulkAction::Archive,
        Act::Spam if av.not_spam => BulkAction::NotSpam,
        Act::Spam => BulkAction::Spam,
        Act::Delete if av.delete_forever => BulkAction::DeleteForever,
        Act::Delete => BulkAction::Trash,
        Act::Read => BulkAction::MarkRead,
        Act::Unread => BulkAction::MarkUnread,
        Act::Star if av.add_star => BulkAction::Star,
        Act::Star => BulkAction::Unstar,
        Act::Move(f) => BulkAction::MoveTo(f.clone()),
    }
}

/// Folders offered by "Move to": real folders other than the current view,
/// minus Sent and Drafts, which mail cannot be moved into; plus Inbox.
pub fn move_targets(folders: &[Folder], view: &str) -> Vec<(String, String)> {
    folders
        .iter()
        .filter(|f| f.id == "inbox" || !crate::mail::SMART_VIEWS.contains(&f.id.as_str()))
        .filter(|f| f.id != view && !matches!(f.id.as_str(), "sent" | "drafts"))
        .map(|f| (f.id.clone(), f.name.clone()))
        .collect()
}

/// Rows leave the current view.
pub fn removes(a: &BulkAction) -> bool {
    !matches!(a, BulkAction::MarkRead | BulkAction::MarkUnread | BulkAction::Star | BulkAction::Unstar)
}

/// Needs a confirmation first.
pub fn is_destructive(a: &BulkAction) -> bool {
    matches!(a, BulkAction::DeleteForever)
}

/// The Undo toast is offered for these only.
pub fn undoable(a: &BulkAction) -> bool {
    matches!(a, BulkAction::Archive | BulkAction::Spam | BulkAction::Trash)
}

/// What the server needs to hear when the user undoes `a` done in `view`.
// NOTE: the sample source ignores it; a real one gets the message back
// where it was. "all" and "today" are not folders, so Inbox is the guess.
pub fn inverse(a: &BulkAction, view: &str) -> Option<BulkAction> {
    let origin = if matches!(view, "all" | "today" | "starred") { "inbox" } else { view };
    match a {
        BulkAction::Archive | BulkAction::Trash | BulkAction::MoveTo(_) => Some(BulkAction::MoveTo(origin.into())),
        BulkAction::Spam => Some(BulkAction::NotSpam),
        BulkAction::NotSpam => Some(BulkAction::Spam),
        _ => None,
    }
}

pub fn toast_text(a: &BulkAction, n: usize) -> String {
    let noun = if n == 1 { "message" } else { "messages" };
    match a {
        BulkAction::Archive => format!("{n} {noun} archived"),
        BulkAction::Spam => format!("{n} {noun} reported as spam"),
        BulkAction::NotSpam => format!("{n} {noun} moved to Inbox"),
        BulkAction::Trash => format!("{n} {noun} moved to Trash"),
        BulkAction::DeleteForever => format!("{n} {noun} deleted forever"),
        BulkAction::MoveTo(_) => format!("{n} {noun} moved"),
        _ => String::new(),
    }
}

/// Everything needed to put rows back.
#[derive(Debug, Default)]
pub struct Undo {
    removed: Vec<(usize, MessageSummary)>,
    /// (id, unread, starred) before the change.
    flags: Vec<(String, bool, bool)>,
}

impl Undo {
    /// `by` new rows went in at the top: the saved positions move down with the rows.
    pub fn shift(&mut self, by: usize) {
        self.removed.iter_mut().for_each(|(i, _)| *i += by);
    }
}

/// Change in the view's unread count; compute before [`apply_local`].
pub fn unread_delta(all: &[MessageSummary], ids: &[String], a: &BulkAction) -> i32 {
    let set: HashSet<&String> = ids.iter().collect();
    let hit = all.iter().filter(|m| set.contains(&m.id));
    match a {
        BulkAction::MarkUnread => hit.filter(|m| !m.unread).count() as i32,
        // Rows that leave the view take their unread count with them.
        BulkAction::MarkRead => -(hit.filter(|m| m.unread).count() as i32),
        _ if removes(a) => -(hit.filter(|m| m.unread).count() as i32),
        _ => 0,
    }
}

/// Optimistic update: drops or re-flags the rows, returning how to undo it.
pub fn apply_local(all: &mut Vec<MessageSummary>, ids: &[String], a: &BulkAction) -> Undo {
    let set: HashSet<&String> = ids.iter().collect();
    let mut undo = Undo::default();

    if removes(a) {
        for (i, m) in all.iter().enumerate() {
            if set.contains(&m.id) {
                undo.removed.push((i, m.clone()));
            }
        }
        all.retain(|m| !set.contains(&m.id));
        return undo;
    }

    for m in all.iter_mut().filter(|m| set.contains(&m.id)) {
        undo.flags.push((m.id.clone(), m.unread, m.starred));
        match a {
            BulkAction::MarkRead => m.unread = false,
            BulkAction::MarkUnread => m.unread = true,
            BulkAction::Star => m.starred = true,
            _ => m.starred = false,
        }
    }
    undo
}

/// Puts rows back where they were (also the rollback after a failure).
pub fn restore(all: &mut Vec<MessageSummary>, undo: Undo) {
    // Ascending, so each insert lands on its original index.
    for (i, m) in undo.removed {
        all.insert(i.min(all.len()), m);
    }
    for (id, unread, starred) in undo.flags {
        if let Some(m) = all.iter_mut().find(|m| m.id == id) {
            m.unread = unread;
            m.starred = starred;
        }
    }
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
