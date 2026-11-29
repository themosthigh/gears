// DUMMY
//! The three `adw::StatusPage` variants every pane uses for non-content states.

use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;

pub fn empty(icon: &str, title: &str, hint: Option<&str>) -> adw::StatusPage {
    let page = adw::StatusPage::new();
    page.set_icon_name(Some(icon));
    page.set_title(title);
    page.set_description(hint);
    page
}

pub fn loading() -> adw::StatusPage {
    // NOTE: `adw::Spinner`, not `gtk::Spinner`: the latter draws the theme's
    // `process-working-symbolic`, which Adwaita does not ship (it drew nothing).
    let spinner = adw::Spinner::new();
    spinner.set_height_request(32);

    let page = adw::StatusPage::new();
    page.set_child(Some(&spinner));
    page
}
