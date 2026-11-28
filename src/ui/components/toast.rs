// DUMMY
//! UndoToast and plain toasts for the mailbox's `adw::ToastOverlay`.

use relm4::adw;

pub fn info(text: &str) -> adw::Toast {
    adw::Toast::new(text)
}

/// A toast with an **Undo** button; `on_undo` runs at most once.
pub fn undo(text: &str, on_undo: impl Fn() + 'static) -> adw::Toast {
    let t = adw::Toast::new(text);
    t.set_button_label(Some("Undo"));
    t.connect_button_clicked(move |t| {
        on_undo();
        t.dismiss();
    });
    t
}
