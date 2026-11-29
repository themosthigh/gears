//! The "Reading" group of the Settings dialog.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

use crate::prefs::{self, BODY_THEMES, BodyTheme};

/// Titles of the body looks, in the order of [`BODY_THEMES`].
const BODY_TITLES: [&str; 3] = ["Adapt automatically", "Always original on white", "Always follow theme"];

fn body_subtitle(t: BodyTheme) -> &'static str {
    match t {
        BodyTheme::Adapt => "Dark mode recolours simple mail; heavily designed mail stays on white.",
        BodyTheme::OriginalOnWhite => "Dark mode shows every message as its author designed it, on white.",
        BodyTheme::FollowTheme => "Dark mode recolours every message, designed ones too (best effort).",
    }
}

/// How message bodies look in dark mode. Applies to messages opened from now
/// on; a message can still be switched from its own header.
fn body_row() -> adw::ComboRow {
    let row = adw::ComboRow::new();
    row.set_title("Message colours in dark mode");
    row.set_model(Some(&gtk::StringList::new(&BODY_TITLES)));

    let at = |t: BodyTheme| BODY_THEMES.iter().position(|b| *b == t).unwrap_or(0) as u32;
    row.set_selected(at(prefs::body_theme()));
    row.set_subtitle(body_subtitle(prefs::body_theme()));

    row.connect_selected_notify(|r| {
        let t = BODY_THEMES.get(r.selected() as usize).copied().unwrap_or_default();
        r.set_subtitle(body_subtitle(t));
        prefs::set_body_theme(t);
    });
    row
}

/// Two rows: opening a message marks it read (the list asks
/// [`prefs::mark_read_on_open`] on every open), and the dark-mode body look.
/// Both apply at once and are saved.
pub fn group() -> adw::PreferencesGroup {
    let row = adw::SwitchRow::new();
    row.set_title("Mark messages as read when opened");
    row.set_subtitle("Turn off to keep a message unread until you mark it yourself.");
    row.set_active(prefs::mark_read_on_open());
    row.connect_active_notify(|r| prefs::set_mark_read_on_open(r.is_active()));

    let group = adw::PreferencesGroup::new();
    group.set_title("Reading");
    group.add(&row);
    group.add(&body_row());
    group
}
