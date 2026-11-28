//! Confirmation before the saved mail is deleted.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

/// Calls `on_confirm` only when the user picks **Clear**.
// NOTE: nothing is lost for good (the mail is still on the server), but the
// list is empty and slow until the next sync, so it is worth the extra click.
pub fn confirm(parent: &impl IsA<gtk::Widget>, on_confirm: impl Fn() + 'static) {
    let dialog = adw::AlertDialog::new(
        Some("Clear saved messages?"),
        Some("Mail saved on this device is deleted and downloaded again as needed. Your mail on Gmail is not touched."),
    );
    dialog.add_responses(&[("cancel", "Cancel"), ("clear", "Clear")]);
    dialog.set_response_appearance("clear", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    dialog.connect_response(None, move |_, response| {
        if response == "clear" {
            on_confirm();
        }
    });
    dialog.present(Some(parent));
}
