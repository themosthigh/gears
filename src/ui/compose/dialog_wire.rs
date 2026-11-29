//! Event wiring of the new-message window: fields, buttons, closing and keys.

use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::dialog::Inner;
use crate::ui::dialogs::discard_draft;

impl Inner {
    /// A callback that reaches this window only while it lives. Closures held
    /// by the window's own widgets must not own it, or it, its web view and the
    /// web process behind it would never be freed.
    pub(super) fn act(self: &Rc<Self>, f: impl Fn(&Rc<Self>) + 'static) -> impl Fn() + 'static {
        let weak = Rc::downgrade(self);
        move || {
            if let Some(i) = weak.upgrade() {
                f(&i);
            }
        }
    }

    /// Like [`act`](Self::act) for callbacks that carry a value.
    pub(super) fn act_with<A: 'static>(self: &Rc<Self>, f: impl Fn(&Rc<Self>, A) + 'static) -> impl Fn(A) + 'static {
        let weak = Rc::downgrade(self);
        move |a| {
            if let Some(i) = weak.upgrade() {
                f(&i, a);
            }
        }
    }

    pub(super) fn wire(self: &Rc<Self>) {
        for e in [&self.w.to, &self.w.cc, &self.w.bcc, &self.w.subject] {
            let refresh = self.act(|i| i.refresh());
            e.connect_changed(move |_| refresh());
        }
        // Cc and Bcc rows appear on demand and take the cursor.
        for (link, row, entry) in [(&self.w.cc_link, &self.w.cc_row, &self.w.cc), (&self.w.bcc_link, &self.w.bcc_row, &self.w.bcc)] {
            let (row, entry) = (row.clone(), entry.clone());
            link.connect_clicked(move |l| {
                row.set_visible(true);
                l.set_visible(false);
                entry.grab_focus();
            });
        }

        let send = self.act(|i| i.request_send());
        self.w.send.connect_clicked(move |_| send());
        let pick = self.act(|i| i.pick_files());
        self.w.attach.connect_clicked(move |_| pick());
        // NOTE: Discard is just "close"; the close handler asks when there is something to lose.
        let win = self.w.window.clone();
        self.w.discard.connect_clicked(move |_| win.close());

        let weak = Rc::downgrade(self);
        self.w.window.connect_close_request(move |win| {
            let Some(i) = weak.upgrade() else { return gtk::glib::Propagation::Proceed };
            // Done (sent or confirmed) closes at once, even though the send was in flight.
            if i.done.get() {
                return gtk::glib::Propagation::Proceed;
            }
            // NOTE: a message being sent keeps its window; closing would lose the answer.
            if i.busy.get() {
                return gtk::glib::Propagation::Stop;
            }
            if !i.content() {
                return gtk::glib::Propagation::Proceed;
            }
            let win = win.clone();
            let again = Rc::downgrade(&i);
            discard_draft::confirm(&i.w.window, move || {
                if let Some(i) = again.upgrade() {
                    i.done.set(true);
                }
                win.close();
            });
            gtk::glib::Propagation::Stop
        });

        // Capture phase: the web view would otherwise see Ctrl+Enter first.
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let send = self.act(|i| i.request_send());
        keys.connect_key_pressed(move |_, key, _, state| {
            let enter = matches!(key, gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter);
            if enter && state.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
                send();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
        self.w.window.add_controller(keys);
        self.wire_drop();
    }
}
