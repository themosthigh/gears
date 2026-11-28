// DUMMY
//! One store per account, opened on first use, and the removal of caches.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use super::store::Store;
use super::{paths, now};
use crate::auth::{self, Account};

pub struct CacheHub {
    dir: PathBuf,
    stores: tokio::sync::Mutex<HashMap<String, Arc<Store>>>,
}

impl CacheHub {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, stores: Default::default() }
    }

    /// The hub of the running app: `<data dir>/cache`.
    pub fn standard() -> Self {
        Self::new(paths::cache_dir())
    }

    /// The account's store, opened (or rebuilt) on first use.
    // NOTE: needs a tokio runtime, so call it from a relm4 command, not from `init`.
    pub async fn store(&self, acct: &Account) -> anyhow::Result<Arc<Store>> {
        let key = acct.email.to_lowercase();
        let mut stores = self.stores.lock().await;
        if let Some(s) = stores.get(&key) {
            return Ok(s.clone());
        }
        let began = std::time::Instant::now();
        let store = Arc::new(Store::open(&paths::db_path(&self.dir, &acct.email), &acct.email).await?);
        tracing::debug!(target: "gears::cache", ms = super::ms(began), "cache open");
        stores.insert(key, store.clone());
        Ok(store)
    }

    /// Deletes everything saved for the account: stops its background work,
    /// closes the database and removes the files.
    pub async fn wipe(&self, acct: &Account) -> anyhow::Result<()> {
        if let Some(store) = self.stores.lock().await.remove(&acct.email.to_lowercase()) {
            store.cancel.cancel();
        }
        Ok(paths::remove_files(&paths::db_path(&self.dir, &acct.email))?)
    }

    /// "Clear saved mail": every account's cache goes; the next use starts fresh.
    pub async fn clear_all(&self) -> anyhow::Result<()> {
        for (_, store) in self.stores.lock().await.drain() {
            store.cancel.cancel();
        }
        for tag in self.tags_on_disk()? {
            paths::remove_files(&self.dir.join(format!("{tag}.sqlite3")))?;
        }
        Ok(())
    }

    /// Bytes the saved mail takes on disk (databases and their side files),
    /// for the Settings dialog. A handful of `stat` calls, so cheap enough to
    /// run on the UI thread.
    pub fn size_on_disk(&self) -> u64 {
        let Ok(tags) = self.tags_on_disk() else { return 0 };
        tags.iter()
            .flat_map(|tag| paths::sidecars(&self.dir.join(format!("{tag}.sqlite3"))))
            .filter_map(|f| std::fs::metadata(f).ok())
            .map(|m| m.len())
            .sum()
    }

    /// Removes the caches of accounts that no longer exist (a removal that
    /// was interrupted, or an account removed by an older version).
    pub async fn sweep_orphans(&self, accounts: &[Account]) -> anyhow::Result<usize> {
        let keep: HashSet<String> = accounts.iter().map(|a| auth::file_tag(&a.email)).collect();
        let mut removed = 0;
        for tag in self.tags_on_disk()?.into_iter().filter(|t| !keep.contains(t)) {
            paths::remove_files(&self.dir.join(format!("{tag}.sqlite3")))?;
            removed += 1;
        }
        tracing::debug!(removed, at = now(), "swept orphaned caches");
        Ok(removed)
    }

    /// Tags of the cache files in the directory (ignores any other file).
    fn tags_on_disk(&self) -> std::io::Result<HashSet<String>> {
        let mut tags = HashSet::new();
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return Ok(tags) };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let stem = name.split(".sqlite3").next().unwrap_or("");
            if name.contains(".sqlite3") && stem.len() == 16 && stem.chars().all(|c| c.is_ascii_hexdigit()) {
                tags.insert(stem.to_string());
            }
        }
        Ok(tags)
    }
}
