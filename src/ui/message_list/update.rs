// DUMMY
//! Update logic of the message list: one handler per input and command.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::prelude::*;

use super::selection::{SelectKind, Tri};
use super::state::{Cmd, MessageList, Msg, Out};
use super::{context_menu, MessageListWidgets};

impl MessageList {
    pub(super) fn handle(
        &mut self,
        w: &MessageListWidgets,
        msg: Msg,
        sender: &ComponentSender<Self>,
        root: &adw::ToolbarView,
    ) {
        match msg {
            Msg::Show { account, view, name } => {
                self.account = Some(account.clone());
                self.view = view;
                self.view_name = name;
                self.query.clear();
                self.search_open = false;
                self.selected = None;
                w.search.set_text("");
                self.reset(sender);

                // Needed by "Move to".
                let source = self.source.clone();
                sender.oneshot_command(async move { Cmd::Folders(account.email.clone(), source.folders(&account).await) });
            }
            Msg::Refresh => self.reset(sender),
            Msg::SearchToggled(open) => {
                // NOTE: search is unavailable while rows are selected.
                if open && !self.selection.is_empty() {
                    return;
                }
                self.search_open = open;
                if open {
                    w.search.grab_focus();
                } else {
                    w.search.set_text("");
                    self.query.clear();
                    self.dirty = true;
                }
            }
            Msg::OpenSearch if self.selection.is_empty() => {
                self.search_open = true;
                w.search.grab_focus();
            }
            Msg::OpenSearch => {}
            Msg::ToggleSidebar => {
                let _ = sender.output(Out::ToggleSidebar);
            }
            Msg::SearchChanged(q) => {
                self.query = q;
                // Selected rows the search hides are dropped.
                self.selection.retain_visible(&self.visible());
                self.dirty = true;
            }
            Msg::FilterChanged(f) => {
                self.filter = f;
                self.selection.clear();
                self.dirty = true;
            }
            Msg::Activated(id) => self.activate(&id, sender),
            Msg::ReplyTo(id) => {
                self.activate(&id, sender);
                let _ = sender.output(Out::Reply);
            }
            Msg::SetStar(id, v) => self.update_all(&id, |m| m.starred = v),
            Msg::SetUnread(id, v) => {
                let was = self.all.iter().find(|m| m.id == id).map(|m| m.unread);
                self.update_all(&id, |m| m.unread = v);
                if was.is_some_and(|w| w != v) {
                    self.unread_delta(if v { 1 } else { -1 }, sender);
                }
            }

            Msg::RowCheck { id, shift } => {
                if shift {
                    self.selection.range_to(&self.visible(), &id);
                } else {
                    self.selection.toggle(&id);
                }
                self.dirty = true;
            }
            Msg::SelectAll => {
                self.selection.select(&self.visible(), SelectKind::All);
                self.dirty = true;
            }
            Msg::SelectKind(k) => {
                self.selection.select(&self.visible(), k);
                self.dirty = true;
            }
            Msg::ToggleAll => {
                // Gmail: a partly or fully ticked box clears; an empty one ticks all.
                let kind = match self.selection.tri(&self.visible()) {
                    Tri::None => SelectKind::All,
                    _ => SelectKind::None,
                };
                self.selection.select(&self.visible(), kind);
                self.dirty = true;
            }
            Msg::ClearSelection => {
                self.selection.clear();
                self.dirty = true;
            }

            Msg::Act(act) => {
                let ids = self.selected_ids();
                self.act(&act, ids, sender, root);
            }
            Msg::ActOn { act, ids } => self.act(&act, ids, sender, root),
            Msg::Confirmed { action, ids } => self.run(action, ids, sender),
            Msg::Undo(op) => self.undo(op, sender),
            Msg::Menu { id, x, y, touch } => self.open_menu(&id, (x, y), touch, sender),

            Msg::NearBottom { near, user } => {
                if user {
                    self.pager.user_scrolled();
                }
                if near {
                    self.load_more(sender, !user);
                }
            }
            Msg::LoadMore => self.load_more(sender, false),
        }
        self.auto_fill(sender);
        self.selecting.set(!self.selection.is_empty());
    }

    pub(super) fn handle_cmd(&mut self, cmd: Cmd, sender: &ComponentSender<Self>) {
        match cmd {
            Cmd::Page(epoch, res) => {
                if !self.on_page(epoch, res) {
                    return;
                }
                self.auto_fill(sender);
            }
            Cmd::Folders(email, res) => {
                // A late answer for another account is ignored.
                if self.account.as_ref().is_some_and(|a| a.email == email) {
                    self.folders = res.unwrap_or_default();
                    self.dirty = true;
                }
            }
            Cmd::Applied(op, res) => {
                if let Err(e) = res {
                    self.roll_back(op, &e.to_string(), sender);
                }
            }
            Cmd::Reverted(res) => {
                if let Err(e) = res {
                    let _ = sender.output(Out::Toast { text: format!("Couldn't undo: {e}"), undo: None });
                }
            }
        }
        self.selecting.set(!self.selection.is_empty());
    }

    /// Opens a message in the reader; it counts as read.
    fn activate(&mut self, id: &str, sender: &ComponentSender<Self>) {
        self.selected = Some(id.to_string());
        if self.all.iter().any(|m| m.id == id && m.unread) {
            self.unread_delta(-1, sender);
        }
        // TODO: persist the read flag through `MailSource::apply`.
        self.update_all(id, |m| m.unread = false);
        if let Some(m) = self.all.iter().find(|m| m.id == id) {
            let _ = sender.output(Out::Selected(m.clone()));
        }
    }

    fn open_menu(&mut self, id: &str, at: (f64, f64), touch: bool, sender: &ComponentSender<Self>) {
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
        context_menu::show(&row, at, &list, &moves, id, &ids, sender);
    }

    pub(super) fn unread_delta(&self, delta: i32, sender: &ComponentSender<Self>) {
        let _ = sender.output(Out::UnreadDelta { view: self.view.clone(), delta });
    }
}
