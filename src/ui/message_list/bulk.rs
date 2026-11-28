// DUMMY
//! Bulk actions: optimistic apply, Undo, rollback on failure.

use relm4::adw;
use relm4::prelude::*;

use super::actions::{self, Act};
use super::state::{Cmd, MessageList, Msg, Op, Out};
use crate::ui::dialogs::delete_forever::confirm as confirm_delete;
use crate::mail::{BulkAction, MailError};

impl MessageList {
    /// Resolves `act` for `ids` and runs it, asking first when destructive.
    pub(super) fn act(&mut self, act: &Act, ids: Vec<String>, sender: &ComponentSender<Self>, root: &adw::ToolbarView) {
        if ids.is_empty() {
            return;
        }
        let action = self.resolve(act, &ids);

        if actions::is_destructive(&action) {
            let s = sender.clone();
            confirm_delete(root, ids.len(), move || s.input(Msg::Confirmed { action: action.clone(), ids: ids.clone() }));
        } else {
            self.run(action, ids, sender);
        }
    }

    /// Applies locally right away, tells the source, and offers Undo.
    pub(super) fn run(&mut self, action: BulkAction, ids: Vec<String>, sender: &ComponentSender<Self>) {
        let Some(acct) = self.account.clone() else { return };

        let delta = actions::unread_delta(&self.all, &ids, &action);
        let undo = actions::apply_local(&mut self.all, &ids, &action);
        self.dirty = true;

        // The reader must not keep showing a message that is gone.
        let open = self.selected.clone().filter(|id| ids.contains(id));
        if actions::removes(&action) {
            self.selection.clear();
            if open.is_some() {
                self.selected = None;
                let _ = sender.output(Out::Cleared);
            }
        } else if let Some(m) = open.and_then(|id| self.all.iter().find(|m| m.id == id)) {
            let _ = sender.output(Out::Updated(m.clone()));
        }
        if delta != 0 {
            self.unread_delta(delta, sender);
        }

        self.next_op += 1;
        let op = self.next_op;
        let text = actions::toast_text(&action, ids.len());
        let undoable = actions::undoable(&action);
        self.ops.insert(op, Op { epoch: self.pager.generation(), action: action.clone(), ids: ids.clone(), undo, unread_delta: delta });

        if !text.is_empty() {
            let _ = sender.output(Out::Toast { text, undo: undoable.then_some(op) });
        }

        let source = self.source.clone();
        sender.oneshot_command(async move { Cmd::Applied(op, source.apply(&acct, &ids, &action).await) });
    }

    /// Restores the rows of `op` if they still belong to this list.
    fn take_back(&mut self, op: u64, sender: &ComponentSender<Self>) -> Option<(BulkAction, Vec<String>)> {
        let o = self.ops.remove(&op)?;
        if o.epoch != self.pager.generation() {
            return None;
        }
        actions::restore(&mut self.all, o.undo);
        self.dirty = true;
        if o.unread_delta != 0 {
            self.unread_delta(-o.unread_delta, sender);
        }
        Some((o.action, o.ids))
    }

    pub(super) fn undo(&mut self, op: u64, sender: &ComponentSender<Self>) {
        let (Some((action, ids)), Some(acct)) = (self.take_back(op, sender), self.account.clone()) else { return };
        // NOTE: the action already reached the source, so it gets the inverse.
        // TODO: deferring the server call until the toast expires would avoid
        // this second round trip.
        let Some(inverse) = actions::inverse(&action, &self.view) else { return };

        let source = self.source.clone();
        sender.oneshot_command(async move { Cmd::Reverted(source.apply(&acct, &ids, &inverse).await) });
    }

    pub(super) fn roll_back(&mut self, op: u64, error: &anyhow::Error, sender: &ComponentSender<Self>) {
        self.take_back(op, sender);
        // A read-only source explains itself; it is not a failure to report.
        let text = if MailError::is_read_only(error) {
            error.to_string()
        } else {
            format!("Couldn't apply the change: {error}")
        };
        let _ = sender.output(Out::Toast { text, undo: None });
    }
}
