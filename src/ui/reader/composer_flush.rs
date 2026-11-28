// DUMMY
//! Getting the editor's exact content out for Send and pop-out.

use std::rc::Rc;
use std::time::Duration;

use relm4::gtk::glib;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::composer::{Inner, Then};
use crate::ui::compose::editor;

/// How long a flush may take before the last known state is used.
const FLUSH_TIMEOUT: Duration = Duration::from_millis(1500);

impl Inner {
    /// Asks the editor for its exact current content, then sends or pops out.
    // NOTE: reports are debounced, so the last keystrokes may not have arrived
    // yet; if the page never answers, the last report is used after a timeout.
    pub(super) fn request(self: &Rc<Self>, then: Then) {
        let editor = self.editor.borrow();
        let Some(ed) = editor.as_ref().filter(|_| self.expanded.get() && !self.busy.get() && self.flushing.get().is_none()) else { return };
        if then == Then::Send && !self.state().can_send() {
            return;
        }
        self.flushing.set(Some(then));
        let id = self.flush_id.get().wrapping_add(1);
        self.flush_id.set(id);
        ed.emit(editor::In::Flush);

        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(FLUSH_TIMEOUT, move || {
            if let Some(i) = weak.upgrade().filter(|i| i.flush_id.get() == id && i.flushing.get().is_some()) {
                tracing::warn!("the editor did not answer in time; using its last report");
                i.flushed();
            }
        });
    }

    pub(super) fn flushed(&self) {
        let Some(then) = self.flushing.take() else { return };
        let (html, line) = (self.html.borrow().clone(), self.w.addr.text().to_string());
        match then {
            Then::Send if self.state().can_send() => (self.on_send)(html, self.mode.get(), line),
            Then::Send => {}
            Then::PopOut => {
                if let Some(f) = self.on_popout.borrow().as_ref() {
                    f(html, self.mode.get(), line);
                }
            }
        }
    }
}
