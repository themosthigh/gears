//! The "Appearance" group of the Settings dialog: System, Light or Dark for
//! the whole app. Applies live and is saved.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

use crate::prefs::{self, APPEARANCES, Appearance};
use crate::ui::appearance;

const TITLES: [&str; 3] = ["System", "Light", "Dark"];

pub fn group() -> adw::PreferencesGroup {
    let row = adw::ComboRow::new();
    row.set_title("Colour scheme");
    row.set_subtitle("Applies to the whole app, messages included.");
    row.set_model(Some(&gtk::StringList::new(&TITLES)));
    row.set_selected(APPEARANCES.iter().position(|a| *a == prefs::appearance()).unwrap_or(0) as u32);

    row.connect_selected_notify(|r| {
        let a = APPEARANCES.get(r.selected() as usize).copied().unwrap_or(Appearance::System);
        prefs::set_appearance(a);
        appearance::apply(a);
    });

    let group = adw::PreferencesGroup::new();
    group.set_title("Appearance");
    group.add(&row);
    group
}
