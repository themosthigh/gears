//! Keys the text view would get wrong for lists: Enter continues the list
//! (or ends it on an empty item) and Backspace at the start of an item turns
//! it back into a plain paragraph.

use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use std::rc::Rc;

use super::para;
use super::session::Session;
use crate::compose::rich::{Layout, List};

/// Sets the list kind of one line; markers follow from `para::normalize`.
fn set_list(buf: &gtk::TextBuffer, session: &Session, line: i32, list: List) {
    let (layout, align, _) = para::shape_of(buf, line);
    session.quietly(|| para::set_shape(buf, line, Layout { list, ..layout }, align));
}

pub(super) fn enter(buf: &gtk::TextBuffer, session: &Session) -> bool {
    if buf.has_selection() {
        return false;
    }
    let line = buf.iter_at_offset(buf.cursor_position()).line();
    let (layout, _, _) = para::shape_of(buf, line);
    if layout.list == List::None {
        return false;
    }

    // An empty item ends the list instead of adding another.
    if para::body_text(buf, line).is_empty() {
        set_list(buf, session, line, List::None);
        session.quietly(|| para::normalize(buf));
        return true;
    }
    buf.insert_at_cursor("\n");
    let next = buf.iter_at_offset(buf.cursor_position()).line();
    set_list(buf, session, next, layout.list);
    session.quietly(|| para::normalize(buf));
    true
}

pub(super) fn backspace(buf: &gtk::TextBuffer, session: &Session) -> bool {
    if buf.has_selection() {
        return false;
    }
    let at = buf.iter_at_offset(buf.cursor_position());
    let len = para::marker_len(buf, at.line());
    if len == 0 || at.line_offset() > len {
        return false;
    }
    set_list(buf, session, at.line(), List::None);
    session.quietly(|| para::normalize(buf));
    true
}

/// Handles the keys above on `view`, before it sees them.
pub fn install(view: &gtk::TextView, session: Rc<Session>) {
    let ctl = gtk::EventControllerKey::new();
    ctl.set_propagation_phase(gtk::PropagationPhase::Capture);

    let buf = view.buffer();
    ctl.connect_key_pressed(move |_, key, _, state| {
        let plain = !state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK);
        let handled = match key {
            gdk::Key::Return | gdk::Key::KP_Enter if plain => enter(&buf, &session),
            gdk::Key::BackSpace if plain => backspace(&buf, &session),
            _ => false,
        };
        if handled { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    view.add_controller(ctl);
}
