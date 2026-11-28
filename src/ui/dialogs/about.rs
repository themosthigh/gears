// DUMMY
//! The About Gears dialog.

use crate::ui::icons;
use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

pub fn show(parent: &impl IsA<gtk::Widget>) {
    let dialog = adw::AboutDialog::new();
    dialog.set_application_name("Gears");
    dialog.set_application_icon(icons::account::APP);
    dialog.set_developer_name("TheMostHigh");
    dialog.set_version(env!("CARGO_PKG_VERSION"));
    dialog.set_license_type(gtk::License::Gpl30);
    dialog.set_comments(
        "An experimental email client, and the spiritual successor of Geary, \
         which was never ported to GTK4.",
    );
    // TODO: point at the real repository once it is public.
    dialog.set_issue_url("https://example.com/gears/issues");
    dialog.present(Some(parent));
}
