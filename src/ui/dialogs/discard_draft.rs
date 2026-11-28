// DUMMY
//! Confirmation before a draft with content is thrown away.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

/// Calls `on_confirm` only when the user picks **Discard**.
pub fn confirm(parent: &impl IsA<gtk::Widget>, on_confirm: impl Fn() + 'static) {
    let dialog = adw::AlertDialog::new(Some("Discard draft?"), Some("What you wrote will be lost."));
    dialog.add_responses(&[("cancel", "Keep Writing"), ("discard", "Discard")]);
    dialog.set_response_appearance("discard", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    dialog.connect_response(None, move |_, response| {
        if response == "discard" {
            on_confirm();
        }
    });
    dialog.present(Some(parent));
}
