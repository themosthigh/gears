//! The Settings dialog (`AdwPreferencesDialog`), opened from the main menu.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

use super::{appearance_settings, avatar_settings, clear_cache, reading_settings, size};
use crate::auth::Account;

/// `accounts` are the signed-in ones, for the contact-photo consent;
/// `saved_bytes` is what the saved mail takes on disk right now; `on_clear`
/// runs after the user confirmed clearing it (the dialog closes first, so the
/// result toast of the main window is not hidden behind it).
pub fn show(parent: &impl IsA<gtk::Widget>, accounts: Vec<Account>, saved_bytes: u64, on_clear: impl Fn() + 'static) {
    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("Settings");

    let button = gtk::Button::with_label("Clear…");
    button.add_css_class("destructive-action");
    button.set_valign(gtk::Align::Center);
    button.set_sensitive(saved_bytes > 0);

    let row = adw::ActionRow::new();
    row.set_title("Saved messages");
    row.set_subtitle(&format!("{} on this device", size::human(saved_bytes)));
    row.add_suffix(&button);

    let group = adw::PreferencesGroup::new();
    group.set_title("Storage");
    group.set_description(Some("Mail is saved so it opens fast and works offline."));
    group.add(&row);

    let page = adw::PreferencesPage::new();
    page.add(&appearance_settings::group());
    page.add(&reading_settings::group());
    page.add(&avatar_settings::group(&dialog, accounts));
    page.add(&group);
    dialog.add(&page);

    let (d, on_clear) = (dialog.clone(), std::rc::Rc::new(on_clear));
    button.connect_clicked(move |b| {
        let (d, on_clear) = (d.clone(), on_clear.clone());
        clear_cache::confirm(b, move || {
            d.close();
            on_clear();
        });
    });

    dialog.present(Some(parent));
}
