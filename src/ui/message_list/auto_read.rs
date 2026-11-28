//! "Mark messages as read when opened": the one place that decides it.
//!
//! `activate` calls [`MessageList::auto_read`] and nothing else; turning the
//! setting off (Settings dialog, applied live) makes that call do nothing:
//! no server write and no optimistic local change. Explicit mark read and
//! unread go through the toolbar and menus and never come here.

use relm4::prelude::*;

use super::state::MessageList;
use crate::mail::{BulkAction, MessageSummary};

/// The action opening `id` stands for, if any. Pure, so it is tested alone.
///
/// `flags` is the source's `Caps::flags`: a source that cannot keep the flag
/// leaves the row as the server has it instead of pretending.
pub fn on_open(enabled: bool, flags: bool, rows: &[MessageSummary], id: &str) -> Option<BulkAction> {
    let unread = rows.iter().any(|m| m.id == id && m.unread);
    (enabled && flags && unread).then_some(BulkAction::MarkRead)
}

impl MessageList {
    /// The single entry point: marks the opened row read when the setting says so.
    pub(super) fn auto_read(&mut self, id: &str, sender: &ComponentSender<Self>) {
        if let Some(action) = on_open(crate::prefs::mark_read_on_open(), self.flags, &self.all, id) {
            // Same optimistic apply and rollback as the toolbar (`bulk.rs`);
            // the empty toast text means no Undo toast for a simple open.
            self.run(action, vec![id.to_string()], sender);
        }
    }
}

#[cfg(test)]
#[path = "auto_read_tests.rs"]
mod tests;
