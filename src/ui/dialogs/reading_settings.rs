//! The "Reading" group of the Settings dialog.

use relm4::adw;
use relm4::adw::prelude::*;

use crate::prefs;

/// One switch: opening a message marks it read. Applies at once (the list
/// asks [`prefs::mark_read_on_open`] on every open) and is saved.
pub fn group() -> adw::PreferencesGroup {
    let row = adw::SwitchRow::new();
    row.set_title("Mark messages as read when opened");
    row.set_subtitle("Turn off to keep a message unread until you mark it yourself.");
    row.set_active(prefs::mark_read_on_open());
    row.connect_active_notify(|r| prefs::set_mark_read_on_open(r.is_active()));

    let group = adw::PreferencesGroup::new();
    group.set_title("Reading");
    group.add(&row);
    group
}
