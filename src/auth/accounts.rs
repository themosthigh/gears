// DUMMY
//! Index of signed-in accounts (`accounts.json`).
//!
//! NOTE: holds emails and display names only, never secrets; tokens live in
//! [`super::storage::SecureStorage`]. The file is private (`0600`) anyway.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::Account;
use super::crypto;

const INDEX_FILE: &str = "accounts.json";

#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Index {
    pub accounts: Vec<Account>,
    /// Email of the account the mailbox opens on.
    pub active: Option<String>,
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

impl Index {
    /// A missing or unreadable file means "no accounts"; the grants are the
    /// source of truth and a fresh sign-in rebuilds the index.
    pub fn load_from(dir: &Path) -> Self {
        std::fs::read(dir.join(INDEX_FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save_to(&self, dir: &Path) -> std::io::Result<()> {
        crypto::ensure_private_dir(dir)?;
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        crypto::write_private(&dir.join(INDEX_FILE), &json)
    }

    /// Adds the account, or replaces the entry with the same email.
    /// The first account ever added becomes the active one.
    pub fn upsert(&mut self, account: Account) {
        match self.accounts.iter_mut().find(|a| same(&a.email, &account.email)) {
            Some(slot) => *slot = account,
            None => {
                if self.active.is_none() {
                    self.active = Some(account.email.clone());
                }
                self.accounts.push(account);
            }
        }
    }

    /// Drops an account. Removing the active one promotes the first remaining.
    pub fn remove(&mut self, email: &str) {
        self.accounts.retain(|a| !same(&a.email, email));

        let active_gone = self.active.as_deref().is_none_or(|a| same(a, email));
        if active_gone {
            self.active = self.accounts.first().map(|a| a.email.clone());
        }
    }

    /// Ignored when the email is not in the index.
    pub fn set_active(&mut self, email: &str) {
        if let Some(a) = self.accounts.iter().find(|a| same(&a.email, email)) {
            self.active = Some(a.email.clone());
        }
    }

    pub fn active_account(&self) -> Option<Account> {
        let active = self.active.as_deref()?;
        self.accounts.iter().find(|a| same(&a.email, active)).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn acct(email: &str) -> Account {
        Account { email: email.into(), name: None }
    }

    #[test]
    fn round_trips_with_private_mode() {
        let dir = tempfile::tempdir().unwrap();
        let mut idx = Index::default();
        idx.upsert(Account { email: "a@x.io".into(), name: Some("Ana".into()) });
        idx.upsert(acct("b@x.io"));
        idx.set_active("b@x.io");
        idx.save_to(dir.path()).unwrap();

        assert_eq!(Index::load_from(dir.path()), idx);
        let mode = std::fs::metadata(dir.path().join(INDEX_FILE)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn upsert_replaces_a_duplicate() {
        let mut idx = Index::default();
        idx.upsert(acct("a@x.io"));
        idx.upsert(Account { email: "A@x.io".into(), name: Some("New".into()) });

        assert_eq!(idx.accounts.len(), 1);
        assert_eq!(idx.accounts[0].name.as_deref(), Some("New"));
    }

    #[test]
    fn removing_the_active_account_picks_another() {
        let mut idx = Index::default();
        idx.upsert(acct("a@x.io"));
        idx.upsert(acct("b@x.io"));
        assert_eq!(idx.active.as_deref(), Some("a@x.io"));

        idx.remove("a@x.io");
        assert_eq!(idx.active.as_deref(), Some("b@x.io"));

        idx.remove("b@x.io");
        assert_eq!(idx.active, None);
        assert!(idx.accounts.is_empty());
    }
}
