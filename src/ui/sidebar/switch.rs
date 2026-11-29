//! Switching the active account: what the sidebar forgets, and the account photo.

use relm4::gtk::gdk;
use relm4::gtk::glib;
use relm4::prelude::*;

use super::state::{Cmd, Msg, Out, Sidebar};
use crate::auth::{self, Account};
use crate::mail::Folder;
use crate::ui::components::account_switcher::AccountSwitcher;
use crate::ui::components::avatar;

/// Drops everything that belonged to the previous account's navigation: the
/// folder list (so its labels and badges never show under the new address),
/// the selected view (back to Inbox) and a failed load's message.
pub(super) fn reset_nav(folders: &mut Vec<Folder>, selected: &mut String, error: &mut Option<String>) {
    folders.clear();
    *selected = "inbox".into();
    *error = None;
}

/// The switcher closes its own popover before reporting.
pub(super) fn wire_switcher(switcher: &AccountSwitcher, sender: &ComponentSender<Sidebar>) {
    let s = sender.clone();
    switcher.connect_add(move || s.input(Msg::AddAccount));
    let s = sender.clone();
    switcher.connect_manage(move || s.input(Msg::ManageAccounts));
}

impl Sidebar {
    /// Timers of spin `epoch`: its minimum time and the give-up fallback.
    ///
    /// NOTE: on the GTK main loop, not the tokio workers: a worker blocked by a
    /// slow load must not be able to delay when the spinner may go away.
    pub(super) fn spin_timers(&self, epoch: u64, sender: &ComponentSender<Self>) {
        use super::refresh::{GIVE_UP, MIN_SHOWN};
        use super::state::Msg;

        let (min, give_up) = (sender.input_sender().clone(), sender.input_sender().clone());
        glib::timeout_add_local_once(MIN_SHOWN, move || min.emit(Msg::SpinMin(epoch)));
        glib::timeout_add_local_once(GIVE_UP, move || give_up.emit(Msg::SpinGiveUp(epoch)));
    }

    /// The user picked another account: show it at once, load its folders and
    /// photo, and tell the mailbox so the list and reader follow.
    pub(super) fn switch_to(&mut self, account: Account, sender: &ComponentSender<Self>) {
        self.active = Some(account.clone());
        reset_nav(&mut self.folders, &mut self.selected, &mut self.error);
        self.load(sender);

        let _ = sender.output(Out::AccountSwitched(account));
    }

    /// Asks for every account's photo (the switcher, the manage dialog and
    /// messages sent from any of them share it): the saved copy first, then
    /// Google. Accounts are the user's own, so this is no third-party lookup.
    pub(super) fn load_photo(&self, sender: &ComponentSender<Self>) {
        for a in self.accounts.clone() {
            sender.oneshot_command(async move { Cmd::Photo(a.email.clone(), auth::load_photo(&a).await) });
        }
    }
}

/// A photo arrived: hand it to the avatar resolver, which updates the avatars
/// on screen. Bytes that do not decode keep the initials.
pub(super) fn set_photo(email: &str, bytes: Option<Vec<u8>>) {
    let texture = bytes.and_then(|b| gdk::Texture::from_bytes(&glib::Bytes::from_owned(b)).ok());
    avatar::set_own_photo(email, texture);
}

/// Accounts that disappeared from the list must not keep showing their photo.
pub(super) fn forget_removed(old: &[Account], new: &[Account]) {
    for gone in old.iter().filter(|o| !new.iter().any(|n| n.email.eq_ignore_ascii_case(&o.email))) {
        avatar::set_own_photo(&gone.email, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fake::{Fake, faker::lorem::en::Word};

    fn generate_sample_folders(count: usize) -> Vec<Folder> {
        (0..count)
            .map(|i| Folder { id: format!("f{i}"), name: Word().fake(), icon: "", unread: i as u32 })
            .collect()
    }

    #[test]
    fn switching_forgets_the_old_accounts_navigation() {
        let mut folders = generate_sample_folders(5);
        let mut selected = "f3".to_string();
        let mut error = Some("offline".to_string());

        reset_nav(&mut folders, &mut selected, &mut error);

        assert!(folders.is_empty());
        assert_eq!(selected, "inbox");
        assert_eq!(error, None);
    }
}
