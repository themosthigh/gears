//! Bulk actions: optimistic apply, Undo, rollback on failure.

use std::collections::{HashMap, HashSet};

use relm4::adw;
use relm4::prelude::*;

use super::actions::{self, Act};
use super::state::{Cmd, MessageList, Msg, Op, Out};
use super::undo::{self, Reversal};
use crate::ui::dialogs::delete_forever::confirm as confirm_delete;
use crate::mail::{ApplyReport, BulkAction, MailError, Validity};

impl MessageList {
    /// Resolves `act` for `ids` and runs it, asking first when destructive.
    pub(super) fn act(&mut self, act: &Act, ids: Vec<String>, sender: &ComponentSender<Self>, root: &adw::ToolbarView) {
        if ids.is_empty() {
            return;
        }
        let action = self.resolve(act, &ids);

        // WARN: deleting for good is only allowed inside Trash and Spam.
        if matches!(action, BulkAction::DeleteForever) && !matches!(self.view.as_str(), "trash" | "spam") {
            return;
        }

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
        let deltas: HashMap<String, i32> =
            ids.iter().map(|id| (id.clone(), actions::unread_delta(&self.all, std::slice::from_ref(id), &action))).collect();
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
        let mut text = actions::toast_text(&action, ids.len());
        // NOTE: say where the messages went, so a move can be checked at a glance.
        if let BulkAction::MoveTo(id) = &action {
            let name = self.folders.iter().find(|f| &f.id == id).map_or(id.as_str(), |f| f.name.as_str());
            let noun = if ids.len() == 1 { "message" } else { "messages" };
            text = format!("{} {noun} moved to {name}", ids.len());
        }
        let undoable = actions::undoable(&action);
        let epoch = self.pager.generation();
        self.ops.insert(op, Op { epoch, action: action.clone(), ids: ids.clone(), undo, unread_delta: delta, deltas, done: vec![] });

        if !text.is_empty() {
            let _ = sender.output(Out::Toast { text, undo: undoable.then_some(op) });
        }

        let source = self.source.clone();
        // NOTE: the cache fills in the UIDVALIDITY it knows (see `CachedSource::apply_report`).
        sender.oneshot_command(async move { Cmd::Applied(op, source.apply_report(&acct, &ids, &action, &Validity::new()).await) });
    }

    /// Restores the rows of `op` if they still belong to this list.
    fn take_back(&mut self, op: u64, sender: &ComponentSender<Self>) -> Option<Op> {
        let mut o = self.ops.remove(&op)?;
        if o.epoch != self.pager.generation() {
            return None;
        }
        actions::restore(&mut self.all, std::mem::take(&mut o.undo));
        self.dirty = true;
        // The reader's toggles must show the restored flags too.
        if let Some(m) = self.selected.as_ref().and_then(|id| self.all.iter().find(|m| &m.id == id)) {
            let _ = sender.output(Out::Updated(m.clone()));
        }
        if o.unread_delta != 0 {
            self.unread_delta(-o.unread_delta, sender);
        }
        Some(o)
    }

    pub(super) fn undo(&mut self, op: u64, sender: &ComponentSender<Self>) {
        let view = self.view.clone();
        let Some(o) = self.take_back(op, sender) else { return };

        // The server may not have answered yet: its mapping decides where the
        // messages are now, so the call waits for it (see `applied`).
        if o.done.is_empty() {
            self.deferred.insert(op, (o.action, view));
            return;
        }
        self.reverse(undo::reversals(&o.action, &view, &o.done), sender);
    }

    /// Sends the calls of an Undo, in order, stopping at the first refusal.
    fn reverse(&self, calls: Vec<Reversal>, sender: &ComponentSender<Self>) {
        let Some(acct) = self.account.clone() else { return };
        let source = self.source.clone();
        // TODO: deferring the server call until the toast expires would avoid this second round trip.
        sender.oneshot_command(async move {
            for call in calls {
                if let Err(e) = source.apply(&acct, &call.ids, &call.action).await {
                    return Cmd::Reverted(Err(e));
                }
            }
            Cmd::Reverted(Ok(()))
        });
    }

    /// The server answered with a report. Rolls back only the rows that failed.
    pub(super) fn applied(&mut self, op: u64, report: ApplyReport, sender: &ComponentSender<Self>) {
        if let Some((action, view)) = self.deferred.remove(&op) {
            // Undo was pressed first: rows are back already, now reverse on the server.
            self.reverse(undo::reversals(&action, &view, &report.done), sender);
            return;
        }
        let Some(o) = self.ops.get_mut(&op) else { return };

        if report.failed.is_empty() {
            o.done = report.done;
            return;
        }
        let failed: HashSet<String> = report.failed_ids().into_iter().collect();
        let (first, total) = (report.failed[0].1.clone(), o.ids.len());
        let lost: i32 = failed.iter().filter_map(|id| o.deltas.get(id)).sum();
        o.unread_delta -= lost;
        let rows = o.undo.take_failed(&failed);
        o.ids.retain(|id| !failed.contains(id));
        o.done = report.done;
        let nothing_left = o.ids.is_empty();

        // Only the refused rows come back; the accepted ones keep their change and their Undo.
        if o.epoch == self.pager.generation() {
            actions::restore(&mut self.all, rows);
            self.dirty = true;
            if lost != 0 {
                self.unread_delta(-lost, sender);
            }
        }
        if nothing_left {
            self.ops.remove(&op);
        }
        let text = format!("Couldn't change {} of {total} messages: {first}", failed.len());
        let _ = sender.output(Out::Toast { text, undo: None });
    }

    pub(super) fn roll_back(&mut self, op: u64, error: &anyhow::Error, sender: &ComponentSender<Self>) {
        self.take_back(op, sender);
        self.deferred.remove(&op);
        // A read-only source explains itself; it is not a failure to report.
        let text = if MailError::is_read_only(error) {
            error.to_string()
        } else {
            format!("Couldn't apply the change: {error}")
        };
        let _ = sender.output(Out::Toast { text, undo: None });
    }
}
