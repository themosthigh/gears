// DUMMY
//! What the user is told after "Clear Saved Mail".

use relm4::adw;
use relm4::prelude::*;

use crate::ui::components::toast;
use crate::ui::message_list::{self, MessageList};

/// Toasts the outcome and, on success, asks the server again: what is on
/// screen came from the cache that was just deleted.
pub fn show(toasts: &adw::ToastOverlay, list: &Controller<MessageList>, ok: bool) {
    toasts.add_toast(toast::info(if ok { "Saved mail cleared" } else { "Couldn't clear saved mail" }));
    if ok {
        list.emit(message_list::Msg::Refresh);
    }
}
