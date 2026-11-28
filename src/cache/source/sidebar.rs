// DUMMY
//! Folders and unread counts: written through, served first from the cache.

use std::collections::HashMap;

use super::CachedSource;
use crate::auth::Account;
use crate::cache::convert::{folder_of, folder_row};
use crate::mail::Folder;

impl CachedSource {
    pub(super) async fn folders_through(&self, acct: &Account) -> anyhow::Result<Vec<Folder>> {
        let folders = self.inner.folders(acct).await?;

        if let Some(store) = self.store(acct).await
            && let Err(e) = self.save_folders(&store, acct, &folders).await
        {
            tracing::warn!(error = %e, "could not save the folders");
        }
        Ok(folders)
    }

    async fn save_folders(&self, store: &crate::cache::Store, acct: &Account, folders: &[Folder]) -> anyhow::Result<()> {
        let mailboxes: HashMap<String, String> = self.sync.mailboxes(acct).await?.into_iter().collect();
        // The listing carries no counts; keep the ones already known.
        let known: HashMap<String, u32> = store.folders().await?.into_iter().map(|r| (r.id, r.unread)).collect();

        let rows: Vec<_> = folders
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let mut f = f.clone();
                if f.unread == 0 {
                    f.unread = known.get(&f.id).copied().unwrap_or(0);
                }
                // Today and Starred are searches inside All Mail, not mailboxes.
                folder_row(&f, mailboxes.get(&f.id).map_or("", String::as_str), i)
            })
            .collect();
        store.save_folders(&rows).await
    }

    pub(super) async fn counts_through(&self, acct: &Account) -> anyhow::Result<HashMap<String, u32>> {
        let counts = self.inner.unread_counts(acct).await?;

        if let Some(store) = self.store(acct).await
            && let Err(e) = store.save_counts(&counts).await
        {
            tracing::warn!(error = %e, "could not save the unread counts");
        }
        Ok(counts)
    }

    /// The saved sidebar; `None` when nothing was saved yet.
    pub(super) async fn saved_folders(&self, acct: &Account) -> Option<Vec<Folder>> {
        let store = self.store(acct).await?;
        let rows = store.folders().await.ok().filter(|r| !r.is_empty())?;
        Some(rows.iter().map(folder_of).collect())
    }
}
