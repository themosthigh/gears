// DUMMY
//! Update logic of the message list: one handler per input and command.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::prelude::*;

use crate::mail::BulkAction;
use super::scope::Change;
use super::selection::{SelectKind, Tri};
use super::state::{Cmd, MessageList, Msg, Out};
use super::MessageListWidgets;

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
                let change = self.scope.enter(&account.email, &view);
                if change == Change::Account {
                    self.reset_for_account();
                }
                // The previous view's rows are gone, so start at the top again.
                if w.scroller.vadjustment().value() != 0.0 {
                    w.scroller.vadjustment().set_value(0.0);
                }

                self.account = Some(account.clone());
                self.view = view;
                self.view_name = name;
                self.query.clear();
                self.applied_text.clear();
                self.search_seq += 1;
                self.search_open = false;
                self.selected = None;
                w.search.set_text("");
                self.restart(sender, false);
                self.start_live(sender);

                // Needed by "Move to".
                let source = self.source.clone();
                sender.oneshot_command(async move { Cmd::Folders(account.email.clone(), source.folders(&account).await) });
            }
            Msg::Refresh => self.restart(sender, true),
            Msg::ToggleSearch => {
                let open = !self.search_open;
                self.handle(w, Msg::SearchToggled(open), sender, root);
            }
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
                    self.search_closed(sender);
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
            Msg::SearchChanged(q) => self.search_changed(q, sender),
            Msg::FilterChanged(f) => self.filter_changed(f, sender),
            Msg::Activated(id) => self.activate(&id, sender),
            Msg::ReplyTo(id) => {
                self.activate(&id, sender);
                let _ = sender.output(Out::Reply);
            }
            // The reader's toggles: same optimistic change, server write and
            // rollback as the toolbar (`run`), so the two never disagree.
            Msg::SetStar(id, v) => {
                let flag = if v { BulkAction::Star } else { BulkAction::Unstar };
                self.run(flag, vec![id], sender);
            }
            Msg::SetUnread(id, v) => {
                let flag = if v { BulkAction::MarkUnread } else { BulkAction::MarkRead };
                self.run(flag, vec![id], sender);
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
            Cmd::Cached(epoch, page) => {
                if !self.on_cached(epoch, page, sender) {
                    return;
                }
            }
            Cmd::Page(epoch, res) => {
                if !self.on_page(epoch, res, sender) {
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
            Cmd::SearchDue(seq) => self.search_due(seq, sender),
            Cmd::Applied(op, res) => match res {
                Ok(report) => self.applied(op, report, sender),
                Err(e) => self.roll_back(op, &e, sender),
            },
            Cmd::Live => self.on_live(sender),
            Cmd::LivePage(epoch, page) => drop(self.on_live_page(epoch, page, sender)),
            Cmd::Reverted(res) => {
                if let Err(e) = res {
                    let _ = sender.output(Out::Toast { text: format!("Couldn't undo: {e}"), undo: None });
                }
            }
        }
        self.selecting.set(!self.selection.is_empty());
    }
}
