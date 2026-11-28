// DUMMY
//! Widget wiring of the message list that needs no model access.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use super::row;
use super::state::{MessageList, Msg};

/// Date group headings: shown whenever a row's day differs from the previous
/// row's, so they need no rows of their own. GTK re-runs this for a row's
/// neighbours on insert/remove, so appended pages stay right.
pub fn date_headers(list: &gtk::ListBox, days: Rc<RefCell<HashMap<String, String>>>) {
    list.set_header_func(move |row, before| {
        let day_of = |r: &gtk::ListBoxRow| days.borrow().get(r.widget_name().as_str()).cloned();
        let current = day_of(row);

        if current.is_some() && current != before.and_then(day_of) {
            row.set_header(Some(&row::date_header(&current.unwrap_or_default())));
        } else {
            row.set_header(None::<&gtk::Widget>);
        }
    });
}

/// Reports how close the view is to its end, on scrolling and on layout changes.
pub fn connect_scrolling(scroller: &gtk::ScrolledWindow, sender: &ComponentSender<MessageList>) {
    let adj = scroller.vadjustment();
    let check = |user: bool| {
        let (adj, s) = (adj.clone(), sender.clone());
        move |_: &gtk::Adjustment| {
            let near = super::paging::near_bottom(adj.value(), adj.page_size(), adj.upper());
            s.input(Msg::NearBottom { near, user });
        }
    };
    adj.connect_value_changed(check(true));
    adj.connect_changed(check(false));

    let s = sender.clone();
    scroller.connect_edge_overshot(move |_, pos| {
        if pos == gtk::PositionType::Bottom {
            s.input(Msg::NearBottom { near: true, user: true });
        }
    });
}

/// Ctrl+A while the list has focus; Esc anywhere in the pane clears the selection.
pub fn install_shortcuts(
    root: &adw::ToolbarView,
    list: &gtk::ScrolledWindow,
    selecting: Rc<Cell<bool>>,
    sender: &ComponentSender<MessageList>,
) {
    let add = |widget: &gtk::Widget, keys: &str, f: Box<dyn Fn() -> bool>| {
        let ctl = gtk::ShortcutController::new();
        if let Some(t) = gtk::ShortcutTrigger::parse_string(keys) {
            let action = gtk::CallbackAction::new(move |_, _| {
                if f() { gtk::glib::Propagation::Stop } else { gtk::glib::Propagation::Proceed }
            });
            ctl.add_shortcut(gtk::Shortcut::new(Some(t), Some(action)));
        }
        widget.add_controller(ctl);
    };

    let s = sender.clone();
    add(list.upcast_ref(), "<Control>a", Box::new(move || { s.input(Msg::SelectAll); true }));

    // NOTE: only consumed while selecting, so Esc still reaches other handlers.
    let s = sender.clone();
    add(root.upcast_ref(), "Escape", Box::new(move || {
        let on = selecting.get();
        if on {
            s.input(Msg::ClearSelection);
        }
        on
    }));
}
