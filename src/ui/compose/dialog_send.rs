//! Sending from the new-message window: validate, ask about a blank subject,
//! read the editor's exact content, build the message and hand it to the
//! source off the UI thread. The window stays locked until the answer.

use std::rc::Rc;
use std::time::Duration;

use relm4::gtk::glib;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::dialog::Inner;
use super::editor;
use crate::compose::check::{self, Gate};
use crate::compose::plain::outgoing_parts;
use crate::compose::retry::fingerprint;
use crate::mail::{self, MailError, new_message, new_message_id};
use crate::ui::dialogs::no_subject;

/// How long a flush may take before the last known state is used.
const FLUSH_TIMEOUT: Duration = Duration::from_millis(1500);

impl Inner {
    /// Send or Ctrl+Enter: checks first, then asks the editor for its content.
    pub(super) fn request_send(self: &Rc<Self>) {
        if self.flushing.get() {
            return;
        }
        match self.gate() {
            Gate::Ready => {}
            // A refused attempt says why instead of doing nothing.
            Gate::Busy => return,
            why => return self.show_note(Some(&why.tip())),
        }

        if check::clean_subject(&self.w.subject.text()).is_empty() {
            let go = self.act(|i| i.flush());
            no_subject::confirm(&self.w.window, move || go());
        } else {
            self.flush();
        }
    }

    /// Asks the editor for its exact current content; `flushed` continues.
    // NOTE: reports are debounced, so the last keystrokes may not have arrived
    // yet; if the page never answers, the last report is used after a timeout.
    fn flush(self: &Rc<Self>) {
        self.show_note(None);
        let editor = self.editor.borrow();
        let Some(ed) = editor.as_ref().filter(|_| !self.busy.get() && !self.flushing.get()) else { return };

        self.flushing.set(true);
        let id = self.flush_id.get().wrapping_add(1);
        self.flush_id.set(id);
        ed.emit(editor::In::Flush);

        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(FLUSH_TIMEOUT, move || {
            if let Some(i) = weak.upgrade().filter(|i| i.flush_id.get() == id && i.flushing.get()) {
                tracing::warn!("the editor did not answer in time; using its last report");
                i.flushed();
            }
        });
    }

    pub(super) fn flushed(self: &Rc<Self>) {
        if self.flushing.replace(false) && self.gate().can_send() {
            self.send_now();
        }
    }

    fn send_now(self: &Rc<Self>) {
        let Ok(parsed) = self.recipients() else { return };
        let me = self.ctx.account.email.clone();
        let subject = self.w.subject.text().to_string();
        let (html, plain) = outgoing_parts(&self.html.borrow());
        let files = mail::out_files(&self.attached.borrow().items);

        // A retry of unchanged content reuses its Message-ID, so the server sees one message.
        let paths: Vec<String> = files.iter().map(|f| f.path.to_string_lossy().into_owned()).collect();
        let print = fingerprint(&[&parsed.to.join(","), &parsed.cc.join(","), &parsed.bcc.join(","), &subject, &html, &paths.join("\0")]);
        let message_id = self.id.borrow_mut().get(print, || new_message_id(&me));

        let out = new_message(&me, parsed, &subject, &plain, html, files, message_id);
        self.set_busy(true);

        // The source works on the app's runtime; the answer comes back to the UI thread.
        let (tx, rx) = relm4::tokio::sync::oneshot::channel();
        let (source, account) = (self.ctx.source.clone(), self.ctx.account.clone());
        relm4::spawn(async move {
            let _ = tx.send(source.send_message(&account, out).await.map(|_| ()));
        });

        let weak = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let res = rx.await.unwrap_or_else(|_| Err(MailError::Network("the send was interrupted".into()).into()));
            if let Some(i) = weak.upgrade() {
                i.sent(res);
            }
        });
    }

    /// The source's answer: close on success, unlock and explain on failure.
    fn sent(self: &Rc<Self>, res: anyhow::Result<()>) {
        match res {
            Ok(()) => {
                self.id.borrow_mut().clear();
                self.done.set(true);
                (self.ctx.toast)("Message sent");
                self.w.window.close();
            }
            // The content stays so nothing typed is lost.
            Err(e) => {
                self.set_busy(false);
                let text = if MailError::is_read_only(&e) { e.to_string() } else { format!("Couldn't send: {e}") };
                self.show_note(Some(&text));
            }
        }
    }
}
