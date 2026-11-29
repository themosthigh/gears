// DUMMY
//! Model, messages and list-building logic of the sidebar.

use std::collections::HashMap;
use std::sync::Arc;

use relm4::adw::prelude::*;
use relm4::gtk;
use relm4::prelude::*;

use crate::ui::components::account_switcher::AccountSwitcher;
use crate::ui::components::section::Section;
use super::{row, SidebarWidgets};
use crate::auth::Account;
use crate::mail::{Folder, MailSource};

/// How many leading entries of `folders()` are smart views.
const SMART_COUNT: usize = 4;

pub struct Sidebar {
    pub(super) source: Arc<dyn MailSource>,
    pub(super) accounts: Vec<Account>,
    pub(super) active: Option<Account>,
    pub(super) folders: Vec<Folder>,
    /// Unread count per account email, filled in lazily.
    pub(super) unread: HashMap<String, u32>,
    pub(super) selected: String,
    pub(super) error: Option<String>,
    pub(super) folders_section: Section,
    /// Opens the new-message window; off while no account is open.
    pub(super) compose: gtk::Button,
    pub(super) switcher: AccountSwitcher,
    /// A list reload is in flight; the list owns the truth and reports every change.
    pub(super) spin: super::refresh::Spin,
}

#[derive(Debug)]
pub enum Msg {
    /// The account set or the active account changed; resets to Inbox.
    SetAccounts { accounts: Vec<Account>, active: Option<Account> },
    ViewActivated(String),
    AccountActivated(String),
    AddAccount,
    ManageAccounts,
    /// The refresh button: forwarded to the mailbox, which owns the list.
    Refresh,
    /// The list started or finished a reload: the refresh button spins meanwhile.
    SetRefreshing(bool),
    /// Timers of the refresh spinner (carry its epoch).
    SpinMin(u64),
    SpinGiveUp(u64),
    /// A bulk action or the reader changed the unread count of `view`.
    AdjustUnread { view: String, delta: i32 },
    /// Live mail arrived: read the unread counts again (authoritative, so the
    /// smart views stay right where a local delta would not).
    RefreshCounts,
}

#[derive(Debug)]
pub enum Out {
    ViewSelected { id: String, name: String },
    AccountSwitched(Account),
    AddAccount,
    RemoveAccount(Account),
    Refresh,
    /// The Compose button.
    Compose,
}

#[derive(Debug)]
pub enum Cmd {
    /// The saved sidebar (with its saved unread counts), ahead of the fresh one.
    Saved(String, Vec<Folder>),
    Folders(String, anyhow::Result<Vec<Folder>>),
    /// Unread count per folder id of the active account, filled in lazily.
    Counts(String, anyhow::Result<HashMap<String, u32>>),
    Unread(String, u32),
    /// An account's profile photo bytes; `None` when it has none.
    Photo(String, Option<Vec<u8>>),
}

/// Applies an unread delta of `view` to the folder list.
// TODO: Today, Starred and the destination folder of a move are not adjusted;
// the next `folders()` fetch corrects them.
pub(super) fn adjust_unread(folders: &mut [Folder], view: &str, delta: i32) {
    let bump = |f: &mut Folder| f.unread = f.unread.saturating_add_signed(delta);
    for f in folders.iter_mut() {
        // Spam and Trash stay out of All Mail.
        let in_all = f.id == "all" && !matches!(view, "spam" | "trash");
        if f.id == view || in_all {
            bump(f);
        }
    }
}

impl Sidebar {
    /// Fetches the active account's folders and every account's unread count.
    pub(super) fn load(&self, sender: &ComponentSender<Self>) {
        self.load_photo(sender);

        if let Some(a) = self.active.clone() {
            let source = self.source.clone();
            sender.command(move |out, _| async move {
                if let Some(saved) = source.cached_folders(&a).await {
                    out.emit(Cmd::Saved(a.email.clone(), saved));
                }
                out.emit(Cmd::Folders(a.email.clone(), source.folders(&a).await));
            });
        }

        // The active account's badge comes with its folder counts.
        for a in self.accounts.iter().filter(|a| Some(*a) != self.active.as_ref()).cloned() {
            let source = self.source.clone();
            sender.command(move |out, _| async move {
                if let Some(saved) = source.cached_unread_counts(&a).await {
                    out.emit(Cmd::Unread(a.email.clone(), saved.get("all").copied().unwrap_or(0)));
                }
                let n = match source.unread_counts(&a).await {
                    Ok(c) => c.get("all").copied().unwrap_or(0),
                    Err(_) => 0,
                };
                out.emit(Cmd::Unread(a.email, n));
            });
        }
    }

    /// Repopulates the lists and the account switcher and restores the selection.
    // NOTE: cheap (tens of rows), so rebuilding beats diffing.
    pub(super) fn rebuild(&self, w: &SidebarWidgets) {
        self.compose.set_sensitive(self.active.is_some());
        let (smart, rest) = self.folders.split_at(SMART_COUNT.min(self.folders.len()));
        let smart_list = &w.smart_list;
        let folder_list = &self.folders_section.list;

        for (list, items) in [(smart_list, smart), (folder_list, rest)] {
            list.remove_all();
            for f in items {
                let r = row::nav(&f.id, f.icon, &f.name, f.unread);
                list.append(&r);
                if f.id == self.selected {
                    list.select_row(Some(&r));
                }
            }
        }
        // Only one list may show a selection at a time.
        if !smart.iter().any(|f| f.id == self.selected) {
            smart_list.unselect_all();
        }
        if !rest.iter().any(|f| f.id == self.selected) {
            folder_list.unselect_all();
        }

        // NOTE: shown instead of a silent empty sidebar when loading failed.
        if let Some(e) = &self.error {
            let l = gtk::Label::new(Some(e));
            l.set_wrap(true);
            l.add_css_class("error");
            folder_list.append(&l);
        }

        // Accounts live in the header switcher and its dialog, not in the lists.
        self.switcher.set_active(self.active.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(id: &str, unread: u32) -> Folder {
        Folder { id: id.into(), name: id.into(), icon: "", unread }
    }

    #[test]
    fn unread_follows_the_view_and_all_mail() {
        let mut v = vec![f("all", 5), f("inbox", 3), f("spam", 1)];
        adjust_unread(&mut v, "inbox", -2);
        assert_eq!((v[0].unread, v[1].unread), (3, 1));

        adjust_unread(&mut v, "spam", -5);
        assert_eq!((v[0].unread, v[2].unread), (3, 0));
    }
}
