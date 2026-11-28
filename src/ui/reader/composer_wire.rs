// DUMMY
//! Event wiring of the reply box: expanding, the mode menu, recipients, the
//! actions row and the keys that act on the whole box.

use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::composer::{Inner, Then};
use super::composer_layout::Mode;
use crate::ui::compose::{editor, editor_web};
use crate::ui::dialogs::discard_draft;

pub(super) fn wire(inner: &Rc<Inner>, menu: &gtk::Box, pop: &gtk::Popover) {
    // Only Reply and Reply all; forward comes with its own milestone.
    for m in [Mode::Reply, Mode::ReplyAll] {
        let b = gtk::Button::with_label(m.label());
        b.add_css_class("flat");
        let (i, pop) = (inner.clone(), pop.clone());
        b.connect_clicked(move |_| {
            i.mode.set(m);
            i.w.addr.set_text(&i.ctx.borrow().line(m));
            pop.popdown();
            i.refresh();
        });
        menu.append(&b);
    }

    let i = inner.clone();
    inner.w.addr.connect_changed(move |_| i.refresh());
    let i = inner.clone();
    inner.w.send.connect_clicked(move |_| i.request(Then::Send));
    let i = inner.clone();
    inner.w.popout.connect_clicked(move |_| i.request(Then::PopOut));
    let i = inner.clone();
    inner.w.attach.connect_clicked(move |_| i.pick_files());
    inner.w.spell.connect_toggled(|c| editor_web::set_spell_check(c.is_active()));

    // The quoted original is shown or hidden inside the page; it is sent either way.
    let i = inner.clone();
    inner.w.chip.connect_toggled(move |c| {
        c.set_tooltip_text(Some(if c.is_active() { "Hide quoted text" } else { "Show quoted text" }));
        if let Some(ed) = i.editor.borrow().as_ref() {
            ed.sender().emit(editor::In::ShowQuote(c.is_active()));
        }
    });

    // Discard asks first when there is something to lose.
    let i = inner.clone();
    inner.w.discard.connect_clicked(move |b| {
        let content = i.has_text.get() || !i.attached.borrow().items.is_empty();
        let again = i.clone();
        let clear = move || again.clear();
        if content { discard_draft::confirm(b, clear) } else { clear() }
    });

    // The resting line becomes the editor when it is used or a character is typed.
    // NOTE: focus alone does not expand it: the window may hand focus to the box
    // on its own, and that must not build a web view nobody asked for. Tab onto
    // the line, then Enter or Space (the button's own activation), opens it.
    let i = inner.clone();
    inner.w.rest.connect_clicked(move |_| i.expand());
    let typing = gtk::EventControllerKey::new();
    let i = inner.clone();
    typing.connect_key_pressed(move |_, key, _, state| {
        let ctrl = state.intersects(gtk::gdk::ModifierType::CONTROL_MASK | gtk::gdk::ModifierType::ALT_MASK);
        match key.to_unicode().filter(|c| !c.is_control() && !c.is_whitespace()) {
            Some(c) if !ctrl => {
                // Kept and typed into the editor once its page is ready (see `Out::Ready`).
                i.pending.borrow_mut().push(c);
                i.expand();
                gtk::glib::Propagation::Stop
            }
            _ => gtk::glib::Propagation::Proceed,
        }
    });
    inner.w.rest.add_controller(typing);

    // Capture phase: the web view would otherwise see these keys first.
    // Ctrl+Enter sends; Escape on an empty draft goes back to the resting line.
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let i = inner.clone();
    keys.connect_key_pressed(move |_, key, _, state| {
        let enter = matches!(key, gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter);
        if enter && state.contains(gtk::gdk::ModifierType::CONTROL_MASK) {
            i.request(Then::Send);
            return gtk::glib::Propagation::Stop;
        }
        if key == gtk::gdk::Key::Escape && i.expanded.get() && !i.has_text.get() && i.attached.borrow().items.is_empty() {
            i.clear();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    inner.w.root.add_controller(keys);
}

impl Inner {
    /// Back to the resting line, focus on it (not re-expanding).
    pub(super) fn clear(self: &Rc<Self>) {
        let had_focus = self.w.root.focus_child().is_some();
        self.collapse();
        self.mode.set(Mode::Reply);
        self.w.addr.set_text(&self.ctx.borrow().line(Mode::Reply));
        self.refresh();
        if had_focus {
            self.quiet.set(true);
            self.w.rest.grab_focus();
            self.quiet.set(false);
        }
    }
}
