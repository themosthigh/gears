// DUMMY
//! Confirmation before messages are deleted for good.

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

/// Calls `on_confirm` only when the user picks **Delete forever**.
// NOTE: Trash is the last stop; unlike the other actions there is no Undo.
pub fn confirm(parent: &impl IsA<gtk::Widget>, count: usize, on_confirm: impl Fn() + 'static) {
    let what = if count == 1 { "This message".to_string() } else { format!("These {count} messages") };
    let dialog = adw::AlertDialog::new(
        Some("Delete forever?"),
        Some(&format!("{what} will be permanently deleted. This cannot be undone.")),
    );
    dialog.add_responses(&[("cancel", "Cancel"), ("delete", "Delete forever")]);
    dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");

    dialog.connect_response(None, move |_, response| {
        if response == "delete" {
            on_confirm();
        }
    });
    dialog.present(Some(parent));
}
