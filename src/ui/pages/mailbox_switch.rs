//! Pointing the list and reader at an account and view (kept apart from the mailbox view code).

use relm4::prelude::*;

use super::mailbox::Mailbox;
use crate::auth::Account;
use crate::ui::message_list;
use crate::ui::reader;

impl Mailbox {
    /// Points the list at a view of the active account and clears the reader.
    pub(super) fn show_view(&self, id: &str, name: &str) {
        if let Some(account) = self.active.clone() {
            let (view, name) = (id.to_string(), name.to_string());
            self.list.emit(message_list::Msg::Show { account, view, name });
            self.reader.emit(reader::Msg::Clear);
        }
    }

    /// The user picked another account: everything on screen belonged to the
    /// old one. The sidebar reloads itself; this resets the rest.
    ///
    /// - List: `Show` drops rows, paging, search, filter, selection and scroll,
    ///   and restarts the live watcher for the new account.
    /// - Reader: `Clear` drops the open message and the unsent reply.
    pub(super) fn switch_account(&mut self, account: &Account) {
        self.active = Some(account.clone());
        self.show_view("inbox", "Inbox");
    }
}
