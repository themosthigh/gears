// DUMMY
//! ContextMenu: the popover on right click, long press, Menu and Shift+F10.
//! It reuses `actions` for what applies, so it never disagrees with the toolbar.

use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::actions::Available;
use super::state::{MessageList, Msg};

pub use super::menu_popover::show;

#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    /// "N selected", shown when the menu acts on the selection.
    Heading(usize),
    Open,
    Reply,
    Read,
    Unread,
    /// `true` adds a star, `false` removes it.
    Star(bool),
    Archive,
    /// Archive view: moves back to the Inbox.
    Unarchive,
    /// Trash view: moves back to the Inbox.
    Untrash,
    Spam,
    NotSpam,
    MoveTo,
    /// `true` is "Delete forever".
    Delete(bool),
    Separator,
    /// `true` ticks the clicked row, `false` unticks it.
    Select(bool),
    SelectAll,
}

impl Entry {
    /// Changes mail, so it cannot work on a read-only source.
    pub fn is_write(&self) -> bool {
        matches!(
            self,
            Entry::Read | Entry::Unread | Entry::Star(_) | Entry::Archive | Entry::Unarchive | Entry::Untrash | Entry::Spam | Entry::NotSpam | Entry::MoveTo | Entry::Delete(_)
        )
    }
}

impl Entry {
    /// Changes only a flag, which a source may keep even when it cannot move mail.
    pub fn is_flag(&self) -> bool {
        matches!(self, Entry::Read | Entry::Unread | Entry::Star(_))
    }
}

/// Gmail's rule: a row inside the selection acts on all of it, any other row
/// acts alone and leaves the selection untouched.
pub fn targets(selected: &[String], row: &str) -> Vec<String> {
    if selected.iter().any(|s| s == row) { selected.to_vec() } else { vec![row.to_string()] }
}

/// Entries in display order for `n` target rows.
pub fn entries(av: &Available, n: usize, row_selected: bool, has_folders: bool) -> Vec<Entry> {
    let mut out = Vec::new();
    if row_selected {
        out.push(Entry::Heading(n));
    }
    // Groups, as in GNOME's own menus: open/reply, flags, moving, then selection.
    if n == 1 {
        out.extend([Entry::Open, Entry::Reply, Entry::Separator]);
    }
    out.push(if av.mark_read { Entry::Read } else { Entry::Unread });
    out.extend([Entry::Star(av.add_star), Entry::Separator]);
    if av.archive {
        out.push(Entry::Archive);
    }
    if av.unarchive {
        out.push(Entry::Unarchive);
    }
    if av.untrash {
        out.push(Entry::Untrash);
    }
    out.push(if av.not_spam { Entry::NotSpam } else { Entry::Spam });
    if has_folders {
        out.push(Entry::MoveTo);
    }
    out.push(Entry::Delete(av.delete_forever));
    out.extend([Entry::Separator, Entry::Select(!row_selected), Entry::SelectAll]);
    out
}

/// Wires every way of opening the menu onto one row.
pub fn attach(row: &gtk::ListBoxRow, id: &str, sender: &ComponentSender<MessageList>) {
    let open = {
        let (s, id) = (sender.clone(), id.to_string());
        move |x: f64, y: f64, touch: bool| s.input(Msg::Menu { id: id.clone(), x, y, touch })
    };

    // Claiming keeps the same press from also activating (opening) the row.
    let right = gtk::GestureClick::new();
    right.set_button(3);
    let o = open.clone();
    right.connect_pressed(move |g, _, x, y| {
        g.set_state(gtk::EventSequenceState::Claimed);
        o(x, y, false);
    });
    row.add_controller(right);

    let long = gtk::GestureLongPress::new();
    long.set_touch_only(true);
    let o = open.clone();
    long.connect_pressed(move |g, x, y| {
        g.set_state(gtk::EventSequenceState::Claimed);
        o(x, y, true);
    });
    row.add_controller(long);

    // Keyboard: the menu appears at the row's left edge, mid height.
    let keys = gtk::ShortcutController::new();
    if let Some(trigger) = gtk::ShortcutTrigger::parse_string("Menu|<Shift>F10") {
        let action = gtk::CallbackAction::new(move |w, _| {
            open(12.0, f64::from(w.height()) / 2.0, false);
            relm4::gtk::glib::Propagation::Stop
        });
        keys.add_shortcut(gtk::Shortcut::new(Some(trigger), Some(action)));
    }
    row.add_controller(keys);
}

#[cfg(test)]
#[path = "context_menu_tests.rs"]
mod tests;
