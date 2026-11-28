// DUMMY
//! ThreadCard: one message of the conversation, collapsed to a line or open.

use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::RelmWidgetExt;

use super::body;
use super::thread::Vis;
use crate::mail::ThreadMessage;
use crate::ui::components::avatar;

fn dim(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.add_css_class("dim-label");
    l.set_xalign(0.0);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l
}

/// Avatar, sender, a second line ("to ..." when open, the snippet when
/// folded), the date, and the body underneath while open. Clicking the header
/// toggles it in place, so the scroll position never jumps.
pub fn build(m: &ThreadMessage, vis: Vis) -> gtk::Box {
    let name = gtk::Label::new(Some(&m.from));
    name.add_css_class("heading");
    name.set_xalign(0.0);
    name.set_ellipsize(gtk::pango::EllipsizeMode::End);

    let sub = dim("");
    let who = gtk::Box::new(gtk::Orientation::Vertical, 0);
    who.set_hexpand(true);
    who.append(&name);
    who.append(&sub);

    let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    head.set_margin_all(10);
    head.append(&avatar::avatar(&m.from, avatar::LARGE));
    head.append(&who);
    let date = dim(&m.date);
    date.set_valign(gtk::Align::Start);
    head.append(&date);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    content.set_margin_bottom(12);
    body::append_body(&content, &m.body);

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.add_css_class("card");
    root.append(&head);
    root.append(&content);
    root.set_visible(vis != Vis::Hidden);

    let open = Rc::new(Cell::new(vis == Vis::Expanded));
    let (snippet, to) = (body::snippet(&m.body), format!("to {}", m.to));
    let apply = {
        let (content, sub, open) = (content.clone(), sub.clone(), open.clone());
        move || {
            content.set_visible(open.get());
            sub.set_label(if open.get() { &to } else { &snippet });
        }
    };
    apply();

    let click = gtk::GestureClick::new();
    click.connect_released(move |_, _, _, _| {
        open.set(!open.get());
        apply();
    });
    head.add_controller(click);
    root
}
