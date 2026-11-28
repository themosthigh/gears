// DUMMY
//! The popover widgets of the context menu; what it lists is decided in
//! `context_menu`.

use crate::ui::icons;
use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;
use relm4::RelmWidgetExt;

use super::actions::Act;
use super::context_menu::Entry;
use super::state::{MessageList, Msg};
use crate::ui::components::menu_item::{item, lock};

fn label_of(e: &Entry) -> (&'static str, &'static str, Option<&'static str>) {
    match e {
        Entry::Open => (icons::message::READ, "Open", Some("Enter")),
        Entry::Reply => (icons::message::REPLY, "Reply", None),
        Entry::Read => (icons::message::READ, "Mark as read", None),
        Entry::Unread => (icons::message::UNREAD, "Mark as unread", None),
        Entry::Star(true) => (icons::message::STARRED, "Add star", None),
        Entry::Star(false) => (icons::message::UNSTARRED, "Remove star", None),
        Entry::Archive => (icons::message::ARCHIVE, "Archive", None),
        Entry::Spam => (icons::message::SPAM, "Report spam", None),
        Entry::NotSpam => (icons::message::SPAM, "Not spam", None),
        Entry::MoveTo => (icons::message::MOVE_TO, "Move to", None),
        Entry::Delete(false) => (icons::message::DELETE, "Delete", None),
        Entry::Delete(true) => (icons::message::DELETE, "Delete forever", None),
        Entry::Select(true) => (icons::account::ACTIVE, "Select", None),
        Entry::Select(false) => (icons::account::ACTIVE, "Deselect", None),
        Entry::SelectAll => (icons::message::SELECT_ALL, "Select all", Some("Ctrl+A")),
        Entry::Heading(_) | Entry::Separator => ("", "", None),
    }
}

/// What a click on `e` sends.
fn message(e: &Entry, row: &str, ids: &[String]) -> Option<Msg> {
    let on = |act| Msg::ActOn { act, ids: ids.to_vec() };
    Some(match e {
        Entry::Open => Msg::Activated(row.into()),
        Entry::Reply => Msg::ReplyTo(row.into()),
        Entry::Read => on(Act::Read),
        Entry::Unread => on(Act::Unread),
        Entry::Star(_) => on(Act::Star),
        Entry::Archive => on(Act::Archive),
        Entry::Spam | Entry::NotSpam => on(Act::Spam),
        Entry::Delete(_) => on(Act::Delete),
        Entry::Select(_) => Msg::RowCheck { id: row.into(), shift: false },
        Entry::SelectAll => Msg::SelectAll,
        Entry::MoveTo | Entry::Heading(_) | Entry::Separator => return None,
    })
}

/// What the menu acts on.
pub struct MenuCtx<'a> {
    /// The row the menu was opened on.
    pub row_id: &'a str,
    /// Rows a click acts on (the selection, or just that row).
    pub ids: &'a [String],
    /// Move and delete entries are disabled.
    pub read_only: bool,
    /// Read, unread and star entries stay enabled even when `read_only`.
    pub flags: bool,
}

/// Opens the menu on `row` at (`x`, `y`).
pub fn show(
    row: &gtk::ListBoxRow,
    (x, y): (f64, f64),
    list: &[Entry],
    moves: &[(String, String)],
    ctx: &MenuCtx,
    sender: &ComponentSender<MessageList>,
) {
    let MenuCtx { row_id, ids, read_only, flags } = ctx;
    let read_only = *read_only;
    let pop = gtk::Popover::new();
    pop.set_parent(row);
    pop.set_has_arrow(false);
    pop.set_halign(gtk::Align::Start);
    pop.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));

    let main = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let stack = gtk::Stack::new();
    stack.add_named(&main, Some("main"));

    for e in list {
        match e {
            Entry::Separator => main.append(&gtk::Separator::new(gtk::Orientation::Horizontal)),
            Entry::Heading(n) => {
                let h = gtk::Label::new(Some(&format!("{n} selected")));
                h.add_css_class("heading");
                h.set_xalign(0.0);
                h.set_margin_all(6);
                main.append(&h);
            }
            Entry::MoveTo => {
                let (icon, text, _) = label_of(e);
                let b = item(icon, &format!("{text}  \u{25b8}"), None);
                if read_only {
                    lock(&b);
                }
                let st = stack.clone();
                b.connect_clicked(move |_| st.set_visible_child_name("move"));
                main.append(&b);
            }
            _ => {
                let (icon, text, accel) = label_of(e);
                let b = item(icon, text, accel);
                if read_only && e.is_write() && !(*flags && e.is_flag()) {
                    lock(&b);
                }
                if let Some(msg) = message(e, row_id, ids) {
                    let (s, p) = (sender.clone(), pop.clone());
                    let msg = std::cell::RefCell::new(Some(msg));
                    b.connect_clicked(move |_| {
                        p.popdown();
                        if let Some(m) = msg.borrow_mut().take() {
                            s.input(m);
                        }
                    });
                }
                main.append(&b);
            }
        }
    }

    // Nested page for "Move to".
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let back = item(icons::chrome::BACK, "Back", None);
    let st = stack.clone();
    back.connect_clicked(move |_| st.set_visible_child_name("main"));
    page.append(&back);
    for (id, name) in moves {
        let b = gtk::Button::with_label(name);
        b.add_css_class("flat");
        let (s, p, ids, id) = (sender.clone(), pop.clone(), ids.to_vec(), id.clone());
        b.connect_clicked(move |_| {
            p.popdown();
            s.input(Msg::ActOn { act: Act::Move(id.clone()), ids: ids.clone() });
        });
        page.append(&b);
    }
    stack.add_named(&page, Some("move"));

    pop.set_child(Some(&stack));
    // The popover is rebuilt per opening: unparent once closed (focus returns
    // to the row on its own for auto-hiding popovers).
    pop.connect_closed(|p| {
        let p = p.clone();
        relm4::gtk::glib::idle_add_local_once(move || p.unparent());
    });
    pop.popup();
}
