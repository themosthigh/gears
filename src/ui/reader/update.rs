// DUMMY
//! Update logic of the reader pane.

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use crate::mail::MailError;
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
                self.pending_focus = false;
                self.load(sender);
            }
            Msg::Clear => {
                self.current = None;
                self.thread.clear();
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
            Msg::Send(text) => self.send(text, sender),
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
            Cmd::Loaded(id, res) => {
                // Ignore answers for a message that is no longer selected.
                if self.current.as_ref().map(|c| &c.id) != Some(&id) {
                    return;
                }
                match res {
                    Ok(m) => {
                        thread::render(&widgets.subject, &widgets.thread_box, &m);
                        self.thread = m.thread;
                        self.state = State::Showing;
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
                        if thread::append(&mut self.thread, m.clone()) {
                            thread::append_card(&widgets.thread_box, &m);
                        }
                        self.reply.reset();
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

/// Brings the newest card into view once layout has made room for it.
fn scroll_to_end(scroller: &gtk::ScrolledWindow) {
    let adj = scroller.vadjustment();
    gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(60), move || {
        adj.set_value(adj.upper() - adj.page_size());
    });
}
