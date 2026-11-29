//! The twin: a copy of a card's header that stands in for it while pinned.

use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::{Pin, Pins, View, span_of};
use crate::ui::reader::card::card_input;
use crate::ui::reader::card_header::Header;

impl Pins {
    /// Fills the twin with a copy of `pin`'s header; a click folds the card and
    /// leaves its folded header at the top, where the twin was.
    pub(super) fn copy_header(&self, v: &View, pin: &Pin) {
        while let Some(c) = v.twin.first_child() {
            v.twin.remove(&c);
        }

        let head = Header::build(&pin.msg, chrono::Local::now().naive_local());
        head.set_open(true);
        head.row.set_focusable(false);
        head.row.update_state(&[gtk::accessible::State::Hidden(true)]);

        let (toggle, root, view) = (pin.toggle.clone(), pin.root.clone(), v.content.clone());
        let adj = v.scroller.vadjustment();
        card_input::click(&head.row, Rc::new(move || {
            let adj = adj.clone();
            let top = span_of(&view, &root).map(|s| s.0);
            toggle();
            // NOTE: after layout, or the old, taller content would clamp the position.
            gtk::glib::idle_add_local_once(move || top.into_iter().for_each(|t| adj.set_value(t)));
        }));
        v.twin.append(&head.row);
    }
}
