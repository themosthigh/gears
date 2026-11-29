//! How a message header takes input: a click anywhere on it, or Enter and
//! Space while it has focus, run one action (fold or unfold).

use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

/// Click and keyboard handling for `row`, which acts like a button.
pub fn wire(row: &gtk::Box, act: Rc<dyn Fn()>) {
    click(row, act.clone());

    let key = gtk::EventControllerKey::new();
    key.connect_key_pressed(move |_, k, _, _| {
        use gtk::gdk::Key;
        if matches!(k, Key::Return | Key::KP_Enter | Key::space) {
            act();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    row.add_controller(key);
}

/// The pointer half of [`wire`], also used alone by the pinned copy of a header.
pub fn click(row: &gtk::Box, act: Rc<dyn Fn()>) {
    let gesture = gtk::GestureClick::new();
    let r = row.clone();
    gesture.connect_released(move |_, _, _, _| {
        r.unset_state_flags(gtk::StateFlags::ACTIVE);
        r.grab_focus();
        act();
    });

    // NOTE: GTK does not mark a plain gesture target as pressed; the CSS `:active` look needs it.
    let (r1, r2) = (row.clone(), row.clone());
    gesture.connect_pressed(move |_, _, _, _| r1.set_state_flags(gtk::StateFlags::ACTIVE, false));
    gesture.connect_stopped(move |_| r2.unset_state_flags(gtk::StateFlags::ACTIVE));
    row.add_controller(gesture);
}
