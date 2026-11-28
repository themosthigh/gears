// DUMMY
//! Event wiring of the reply box: mode menu, Send, expand and the Enter key.

use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::composer::Inner;
use super::composer_layout::Mode;

pub(super) fn wire(inner: &Rc<Inner>, menu: &gtk::Box, pop: &gtk::Popover) {
    for m in [Mode::Reply, Mode::ReplyAll] {
        let b = gtk::Button::with_label(m.label());
        b.add_css_class("flat");
        let (i, pop) = (inner.clone(), pop.clone());
        b.connect_clicked(move |_| {
            i.mode.set(m);
            i.w.mode_btn.set_label(m.label());
            pop.popdown();
            i.refresh();
        });
        menu.append(&b);
    }

    let i = inner.clone();
    inner.w.send.connect_clicked(move |_| i.send_now());
    let i = inner.clone();
    inner.w.expand.connect_clicked(move |_| i.set_expanded(!i.expanded.get()));

    // Capture phase: the text view would otherwise insert the newline first.
    // Enter sends and Shift+Enter breaks the line, as in chat apps.
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let i = inner.clone();
    keys.connect_key_pressed(move |_, key, _, state| {
        let enter = matches!(key, gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter);
        if enter && !state.contains(gtk::gdk::ModifierType::SHIFT_MASK) {
            i.send_now();
            gtk::glib::Propagation::Stop
        } else {
            gtk::glib::Propagation::Proceed
        }
    });
    inner.w.view.add_controller(keys);

    let i = inner.clone();
    inner.w.view.buffer().connect_changed(move |_| i.refresh());
    // Wrapping only shows up once the view has been laid out.
    let i = inner.clone();
    inner.w.scroll.vadjustment().connect_changed(move |_| i.refresh());
}
