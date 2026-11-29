//! One message of the conversation, folded to a line or open. Flat like
//! Gmail: no card chrome, only a thin separator between messages.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::card_header::Header;
use super::ctx::Ctx;
use super::thread::sticky::Pin;
use super::thread::Vis;
use super::{attachments, body_view};
use crate::mail::ThreadMessage;

#[path = "card_input.rs"]
pub(super) mod card_input;

/// Header on top, body underneath while open. Clicking the header, or Enter
/// or Space on it, toggles it in place, so the scroll position never jumps.
/// The `Pin` lets the sticky header draw a twin of this one and fold the card.
pub fn build(m: &ThreadMessage, vis: Vis, ctx: &Rc<Ctx>) -> (gtk::Box, Pin) {
    let head = Rc::new(Header::build(m, chrono::Local::now().naive_local()));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_start(8);
    content.set_margin_end(8);
    content.set_margin_top(4);
    content.set_margin_bottom(16);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.add_css_class("thread-message");
    // NOTE: the id is how a redraw finds what the reader folded or opened (see `thread::render`).
    root.set_widget_name(&m.id);
    root.append(&head.row);
    root.append(&content);

    let open = Rc::new(Cell::new(vis == Vis::Expanded));
    let (msg, ctx) = (Rc::new(m.clone()), ctx.clone());
    let apply = {
        let (root, content, head, open, msg) = (root.clone(), content.clone(), head.clone(), open.clone(), msg.clone());
        move || {
            // NOTE: the body (and its web view) exists only while the message is open,
            // which keeps a long thread from holding one web view per message. The
            // view is built the first time a card opens and dropped when it closes.
            match (open.get(), content.first_child().is_some()) {
                (true, false) => {
                    content.append(&body_view::build(&msg, &ctx));
                    if let Some(files) = attachments::row(&msg, &ctx) {
                        content.append(&files);
                    }
                }
                (false, true) => {
                    while let Some(c) = content.first_child() {
                        content.remove(&c);
                    }
                }
                _ => {}
            }

            content.set_visible(open.get());
            head.set_open(open.get());
            if open.get() { root.remove_css_class("collapsed") } else { root.add_css_class("collapsed") }
        }
    };
    apply();

    let toggle: Rc<dyn Fn()> = Rc::new(move || {
        open.set(!open.get());
        apply();
    });
    card_input::wire(&head.row, toggle.clone());

    let pin = Pin { root: root.clone(), msg, toggle };
    (root, pin)
}
