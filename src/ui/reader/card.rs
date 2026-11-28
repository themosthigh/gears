//! One message of the conversation, folded to a line or open. Flat like
//! Gmail: no card chrome, only a thin separator between messages.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::card_header::Header;
use super::ctx::Ctx;
use super::thread::Vis;
use super::{attachments, body, body_view};
use crate::mail::ThreadMessage;

/// Header on top, body underneath while open. Clicking the header, or Enter
/// or Space on it, toggles it in place, so the scroll position never jumps.
pub fn build(m: &ThreadMessage, vis: Vis, ctx: &Rc<Ctx>) -> gtk::Box {
    let head = Rc::new(Header::build(m, &body::snippet(&m.body), chrono::Local::now().naive_local()));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_start(8);
    content.set_margin_end(8);
    content.set_margin_top(4);
    content.set_margin_bottom(16);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.add_css_class("thread-message");
    root.append(&head.row);
    root.append(&head.details);
    root.append(&content);

    let open = Rc::new(Cell::new(vis == Vis::Expanded));
    let (msg, ctx) = (Rc::new(m.clone()), ctx.clone());
    let apply = {
        let (root, content, head, open) = (root.clone(), content.clone(), head.clone(), open.clone());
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

    let toggle = {
        let open = open.clone();
        Rc::new(move || {
            open.set(!open.get());
            apply();
        })
    };

    let click = gtk::GestureClick::new();
    let (t, row) = (toggle.clone(), head.row.clone());
    click.connect_released(move |_, _, _, _| {
        row.unset_state_flags(gtk::StateFlags::ACTIVE);
        row.grab_focus();
        t();
    });
    // NOTE: GTK does not mark a plain gesture target as pressed; the CSS `:active` look needs it.
    let (r1, r2) = (head.row.clone(), head.row.clone());
    click.connect_pressed(move |_, _, _, _| r1.set_state_flags(gtk::StateFlags::ACTIVE, false));
    click.connect_stopped(move |_| r2.unset_state_flags(gtk::StateFlags::ACTIVE));
    head.row.add_controller(click);

    // Keyboard access: the row is focusable and acts like a button.
    let key = gtk::EventControllerKey::new();
    key.connect_key_pressed(move |_, k, _, _| {
        use gtk::gdk::Key;
        if matches!(k, Key::Return | Key::KP_Enter | Key::space) {
            toggle();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    head.row.add_controller(key);
    root
}
