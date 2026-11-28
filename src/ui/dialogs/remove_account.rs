// DUMMY
//! Confirmation before an account is removed.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

/// Calls `on_confirm` only when the user picks **Remove**.
// NOTE: removing revokes the grant at Google, which cannot be undone, so it
// is worth the extra click.
pub fn confirm(parent: &impl IsA<gtk::Widget>, email: &str, on_confirm: impl Fn() + 'static) {
    let dialog = adw::AlertDialog::new(
        Some("Remove account?"),
        Some(&format!(
            "{email} will be signed out and Gears loses access to it. \
             You can add it again later."
        )),
    );
    dialog.add_responses(&[("cancel", "Cancel"), ("remove", "Remove")]);
    dialog.set_response_appearance("remove", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    dialog.connect_response(None, move |_, response| {
        if response == "remove" {
            on_confirm();
        }
    });
    dialog.present(Some(parent));
}
