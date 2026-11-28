// DUMMY
//! What clicking, opening and right-clicking a row does.

use relm4::prelude::*;

use super::context_menu;
use super::menu_popover::MenuCtx;
use super::state::{MessageList, Out};

impl MessageList {
    /// Opens a message in the reader; it counts as read.
    pub(super) fn activate(&mut self, id: &str, sender: &ComponentSender<Self>) {
        self.selected = Some(id.to_string());
        // NOTE: a read-only source cannot keep the flag, so the row stays as
        // the server has it instead of pretending.
        if !self.read_only {
            if self.all.iter().any(|m| m.id == id && m.unread) {
                self.unread_delta(-1, sender);
            }
            // TODO: persist the read flag through `MailSource::apply`.
            self.update_all(id, |m| m.unread = false);
        }
        if let Some(m) = self.all.iter().find(|m| m.id == id) {
            let _ = sender.output(Out::Selected(m.clone()));
        }
    }

    pub(super) fn open_menu(&mut self, id: &str, at: (f64, f64), touch: bool, sender: &ComponentSender<Self>) {
        // Long press on a fresh row starts selection mode, like Gmail mobile.
        if touch && self.selection.is_empty() {
            self.selection.toggle(id);
            self.dirty = true;
            return;
        }

        let Some(row) = self.rows.iter().find(|r| r.id == id).map(|r| r.row.clone()) else { return };
        let ids = context_menu::targets(&self.selected_ids(), id);
        let av = super::actions::available(&self.view, &self.rows_of(&ids));

        let moves = super::actions::move_targets(&self.folders, &self.view);
        let list = context_menu::entries(&av, ids.len(), self.selection.contains(id), !moves.is_empty());
        let ctx = MenuCtx { row_id: id, ids: &ids, read_only: self.read_only };
        context_menu::show(&row, at, &list, &moves, &ctx, sender);
    }

    pub(super) fn unread_delta(&self, delta: i32, sender: &ComponentSender<Self>) {
        let _ = sender.output(Out::UnreadDelta { view: self.view.clone(), delta });
    }
}
