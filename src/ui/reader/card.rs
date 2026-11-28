//! One message of the conversation, collapsed to a line or open. Flat like
//! Gmail: no card chrome, only a thin separator between messages.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::card_header::{self, BODY_INDENT};
use super::ctx::Ctx;
use super::thread::Vis;
use super::{attachments, body, body_view};
use crate::mail::ThreadMessage;

/// Header on top, body underneath while open. Clicking the header toggles it
/// in place, so the scroll position never jumps.
pub fn build(m: &ThreadMessage, vis: Vis, ctx: &Rc<Ctx>) -> gtk::Box {
    let head = card_header::build(m);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_start(BODY_INDENT);
    content.set_margin_end(12);
    content.set_margin_bottom(16);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.add_css_class("thread-message");
    root.append(&head.row);
    root.append(&head.details);
    root.append(&content);
    root.set_visible(vis != Vis::Hidden);

    let open = Rc::new(Cell::new(vis == Vis::Expanded));
    let (msg, ctx) = (Rc::new(m.clone()), ctx.clone());
    let (snippet, to) = (body::snippet(&m.body), card_header::recipient_line(m));
    let apply = {
        let (root, content, sub, details, open) = (root.clone(), content.clone(), head.sub.clone(), head.details.clone(), open.clone());
        move || {
            // NOTE: the body (and its web view) exists only while the message is open,
            // which keeps a long thread from holding one web view per message.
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
            sub.set_label(if open.get() { &to } else { &snippet });

            // The details only make sense on an open message.
            details.set_visible(open.get());
            if open.get() { root.remove_css_class("collapsed") } else { root.add_css_class("collapsed") }
        }
    };
    apply();

    let click = gtk::GestureClick::new();
    click.connect_released(move |_, _, _, _| {
        open.set(!open.get());
        apply();
    });
    head.row.add_controller(click);
    root
}
