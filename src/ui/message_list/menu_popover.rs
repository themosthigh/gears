// DUMMY
//! The context menu as a real `gtk::PopoverMenu`: a `gio::Menu` model, so
//! "Move to" is a native submenu (arrow, back header, keyboard navigation)
//! and disabled entries are disabled actions. What it lists is decided in
//! `context_menu`.

use relm4::gtk;
use relm4::gtk::gio;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::actions::Act;
use super::context_menu::Entry;
use super::state::{MessageList, Msg};

/// The action group the menu's actions live in (`ctx.<name>`).
const GROUP: &str = "ctx";

/// Action name, label and accelerator hint of an entry.
/// NOTE: no icons: an `icon` attribute stops GTK right-aligning the submenu
/// arrow and the accelerators, and the standard GNOME menus have none.
fn describe(e: &Entry) -> (&'static str, &'static str, Option<&'static str>) {
    match e {
        Entry::Open => ("open", "Open", Some("Return")),
        Entry::Reply => ("reply", "Reply", None),
        Entry::Read => ("read", "Mark as read", None),
        Entry::Unread => ("unread", "Mark as unread", None),
        Entry::Star(true) => ("star", "Add star", None),
        Entry::Star(false) => ("star", "Remove star", None),
        Entry::Archive => ("archive", "Archive", None),
        Entry::Unarchive => ("to-inbox", "Unarchive", None),
        Entry::Untrash => ("to-inbox", "Restore from trash", None),
        Entry::Spam => ("spam", "Report spam", None),
        Entry::NotSpam => ("spam", "Not spam", None),
        Entry::MoveTo => ("", "Move to", None),
        Entry::Delete(false) => ("delete", "Delete", None),
        Entry::Delete(true) => ("delete", "Delete forever", None),
        Entry::Select(true) => ("select", "Select", None),
        Entry::Select(false) => ("select", "Deselect", None),
        Entry::SelectAll => ("select-all", "Select all", Some("<Control>a")),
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
        Entry::Unarchive | Entry::Untrash => on(Act::Inbox),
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

/// A menu item for `e`, wired to the action `ctx.<name>`.
fn menu_item(e: &Entry) -> gio::MenuItem {
    let (name, label, accel) = describe(e);
    let item = gio::MenuItem::new(Some(label), Some(&format!("{GROUP}.{name}")));
    if let Some(a) = accel {
        item.set_attribute_value("accel", Some(&a.to_variant()));
    }
    item
}

/// Registers the action behind `e` once (entries sharing a name, such as the
/// two star labels, never appear together).
fn add_action(group: &gio::SimpleActionGroup, e: &Entry, enabled: bool, ctx: &MenuCtx, sender: &ComponentSender<MessageList>) {
    let (name, ..) = describe(e);
    let action = gio::SimpleAction::new(name, None);
    action.set_enabled(enabled);

    let (e, row, ids, s) = (e.clone(), ctx.row_id.to_string(), ctx.ids.to_vec(), sender.clone());
    action.connect_activate(move |_, _| {
        if let Some(m) = message(&e, &row, &ids) {
            s.input(m);
        }
    });
    group.add_action(&action);
}

/// The "Move to" submenu: one item per folder, all running `ctx.move` with
/// the folder id as its target.
fn move_submenu(moves: &[(String, String)]) -> gio::Menu {
    let sub = gio::Menu::new();
    for (id, name) in moves {
        let item = gio::MenuItem::new(Some(name), None);
        item.set_action_and_target_value(Some(&format!("{GROUP}.move")), Some(&id.to_variant()));
        sub.append_item(&item);
    }
    sub
}

fn add_move_action(group: &gio::SimpleActionGroup, enabled: bool, ctx: &MenuCtx, sender: &ComponentSender<MessageList>) {
    let action = gio::SimpleAction::new("move", Some(glib::VariantTy::STRING));
    action.set_enabled(enabled);

    let (ids, s) = (ctx.ids.to_vec(), sender.clone());
    action.connect_activate(move |_, target| {
        if let Some(id) = target.and_then(|t| t.str()) {
            s.input(Msg::ActOn { act: Act::Move(id.to_string()), ids: ids.clone() });
        }
    });
    group.add_action(&action);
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
    let group = gio::SimpleActionGroup::new();
    let menu = gio::Menu::new();
    // A heading or a separator starts a new section; items go into the last one.
    let mut section = gio::Menu::new();
    let mut title: Option<String> = None;

    let flush = |section: &mut gio::Menu, title: &mut Option<String>| {
        if section.n_items() > 0 {
            menu.append_section(title.take().as_deref(), section);
        }
        *section = gio::Menu::new();
    };

    for e in list {
        match e {
            Entry::Separator => flush(&mut section, &mut title),
            Entry::Heading(n) => {
                flush(&mut section, &mut title);
                title = Some(format!("{n} selected"));
            }
            Entry::MoveTo => {
                let item = gio::MenuItem::new_submenu(Some("Move to"), &move_submenu(moves));
                section.append_item(&item);
                add_move_action(&group, !(ctx.read_only), ctx, sender);
            }
            _ => {
                section.append_item(&menu_item(e));
                let locked = ctx.read_only && e.is_write() && !(ctx.flags && e.is_flag());
                add_action(&group, e, !locked, ctx, sender);
            }
        }
    }
    flush(&mut section, &mut title);

    let pop = gtk::PopoverMenu::from_model(Some(&menu));
    pop.insert_action_group(GROUP, Some(&group));
    pop.set_parent(row);
    pop.set_has_arrow(false);
    pop.set_halign(gtk::Align::Start);
    pop.set_pointing_to(Some(&gtk::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));

    // The popover is rebuilt per opening: unparent once closed (focus returns
    // to the row on its own for auto-hiding popovers).
    pop.connect_closed(|p| {
        let p = p.clone();
        glib::idle_add_local_once(move || p.unparent());
    });
    pop.popup();
}
