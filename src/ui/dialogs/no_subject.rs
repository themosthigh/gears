//! Confirmation before a message without a subject goes out.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

/// Calls `on_confirm` only when the user picks **Send**.
pub fn confirm(parent: &impl IsA<gtk::Widget>, on_confirm: impl Fn() + 'static) {
    let dialog = adw::AlertDialog::new(Some("Send without a subject?"), Some("The message has no subject line."));
    dialog.add_responses(&[("cancel", "Cancel"), ("send", "Send")]);
    dialog.set_response_appearance("send", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    dialog.connect_response(None, move |_, response| {
        if response == "send" {
            on_confirm();
        }
    });
    dialog.present(Some(parent));
}
