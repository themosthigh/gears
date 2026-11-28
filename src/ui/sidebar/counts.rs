// DUMMY
//! The authoritative unread counts of the active account, fetched off the UI thread.

use relm4::prelude::*;

use super::state::{Cmd, Sidebar};

impl Sidebar {
    /// Asks the source for the unread count of every folder; the answer comes
    /// back as [`Cmd::Counts`]. Used after the folder list and after live mail.
    pub(super) fn refresh_counts(&self, sender: &ComponentSender<Self>) {
        let Some(a) = self.active.clone() else { return };
        let source = self.source.clone();
        sender.oneshot_command(async move { Cmd::Counts(a.email.clone(), source.unread_counts(&a).await) });
    }
}
