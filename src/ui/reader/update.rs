// DUMMY
//! Update logic of the reader pane.

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::mail::MailError;
use crate::ui::message_list::OFFLINE_TOAST;
use super::state::{Cmd, MessageView, Msg, Out, State};
use super::{thread, MessageViewWidgets};

impl MessageView {
    pub(super) fn handle(&mut self, msg: Msg, sender: &ComponentSender<Self>) {
        self.dispatch(msg, sender);
        // The input only makes sense under an open message.
        self.reply.set_visible(matches!(self.state, State::Showing));
    }

    fn dispatch(&mut self, msg: Msg, sender: &ComponentSender<Self>) {
        match msg {
            Msg::Show { account, summary } => {
                self.account = Some(account);
                self.reply.set_recipient(&summary.from);
                self.current = Some(summary);
                // TODO: keep one draft per thread instead of dropping it.
                self.reply.reset();
                self.shown = None;
                self.draft = None;
                self.pending_focus = false;
                self.load(sender);
            }
            Msg::Clear => {
                self.current = None;
                self.pending_focus = false;
                self.thread.clear();
                self.shown = None;
                self.draft = None;
                self.reply.reset();
                self.state = State::Empty;
            }
            Msg::Retry => self.load(sender),
            Msg::Sync(s) => {
                if self.current.as_ref().is_some_and(|c| c.id == s.id) {
                    self.current = Some(s);
                }
            }
            Msg::FocusComposer => {
                if matches!(self.state, State::Showing) {
                    self.reply.focus();
                } else {
                    self.pending_focus = self.current.is_some();
                }
            }
            Msg::Send(html, kind, line) => self.send(html, kind, line, sender),
            Msg::PopOut(html, kind, line) => self.pop_out(html, kind, line),
            // NOTE: programmatic `set_active` from #[watch] re-enters here with
            // the value the model already has, so only real changes are sent.
            Msg::StarToggled(v) => {
                if let Some(c) = self.current.as_mut().filter(|c| c.starred != v) {
                    c.starred = v;
                    let _ = sender.output(Out::StarChanged(c.id.clone(), v));
                }
            }
            Msg::UnreadToggled(v) => {
                if let Some(c) = self.current.as_mut().filter(|c| c.unread != v) {
                    c.unread = v;
                    let _ = sender.output(Out::UnreadChanged(c.id.clone(), v));
                }
            }
        }
    }

    pub(super) fn handle_cmd(
        &mut self,
        widgets: &mut MessageViewWidgets,
        cmd: Cmd,
        sender: ComponentSender<Self>,
    ) {
        match cmd {
            Cmd::Loaded(email, id, res) => {
                // Ignore answers for a message that is no longer selected, or
                // that belongs to the account that was switched away from.
                let same_account = self.account.as_ref().is_some_and(|a| a.email == email);
                if !same_account || self.current.as_ref().map(|c| &c.id) != Some(&id) {
                    return;
                }
                match res {
                    // The saved copy and the server's agree: nothing to redraw.
                    Ok(m) if self.shown.as_ref() == Some(&m) => {}
                    Ok(m) => {
                        // A saved copy is on screen: keep the reading position through the redraw.
                        let kept = self.shown.is_some().then(|| widgets.scroller.vadjustment().value());
                        if let Some(ctx) = self.ctx() {
                            thread::render(&widgets.subject, &widgets.thread_box, &m, &ctx);
                        }
                        if let Some(at) = kept {
                            restore_scroll(&widgets.scroller, at);
                        }
                        self.thread = m.thread.clone();
                        self.refresh_reply_context();
                        self.shown = Some(m);
                        self.state = State::Showing;
                    }
                    // A saved copy is on screen: keep it and say why it may be stale.
                    Err(e) if matches!(self.state, State::Showing) && self.shown.is_some() => {
                        let text = match MailError::of(&e) {
                            Some(MailError::Network(_)) => OFFLINE_TOAST.to_string(),
                            _ => e.to_string(),
                        };
                        let _ = sender.output(Out::Toast(text));
                    }
                    Err(e) => self.state = State::Failed(e.to_string()),
                }
                self.update_view(widgets, sender);
                self.reply.set_visible(matches!(self.state, State::Showing));

                if std::mem::take(&mut self.pending_focus) && matches!(self.state, State::Showing) {
                    self.reply.focus();
                }
            }
            Cmd::Sent(id, res) => {
                if self.current.as_ref().map(|c| &c.id) != Some(&id) {
                    return;
                }
                match res {
                    Ok(m) => {
                        // Delivered: the next reply is a new message with its own id.
                        self.draft = None;
                        if thread::append(&mut self.thread, m.clone()) {
                            if let Some(ctx) = self.ctx() {
                                thread::append_card(&widgets.thread_box, &m, &ctx);
                            }
                        }
                        self.reply.reset();
                        self.refresh_reply_context();
                        scroll_to_end(&widgets.scroller);
                        let _ = sender.output(Out::Toast("Message sent".into()));
                    }
                    // The draft stays so nothing typed is lost.
                    Err(e) => {
                        self.reply.set_busy(false);
                        // A read-only source explains itself; it is not a failure to report.
                        let text = if MailError::is_read_only(&e) { e.to_string() } else { format!("Couldn't send: {e}") };
                        let _ = sender.output(Out::Toast(text));
                    }
                }
            }
        }
    }
}

/// Puts the reading position back once layout has the cards again.
fn restore_scroll(scroller: &gtk::ScrolledWindow, at: f64) {
    let adj = scroller.vadjustment();
    gtk::glib::idle_add_local_once(move || adj.set_value(at));
}

/// Brings the newest card into view once layout has made room for it.
fn scroll_to_end(scroller: &gtk::ScrolledWindow) {
    let adj = scroller.vadjustment();
    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || {
        adj.set_value(adj.upper() - adj.page_size());
    });
}
