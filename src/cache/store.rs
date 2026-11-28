// DUMMY
//! Opening, validating and rebuilding the database file of one account.
//!
//! NOTE: Toasty 0.11 has no pragma or WAL configuration, so the pragmas go
//! through `toasty::sql::query` (the same driver, the same pool).

use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use anyhow::Context;
use toasty::Db;
use toasty_driver_sqlite::Sqlite;

use super::models::*;
use super::{FORMAT_VERSION, paths};
use crate::auth;

/// Readers run concurrently under WAL; writers are serialised by `writer`.
const POOL_SIZE: usize = 4;

/// One account's cache.
pub struct Store {
    pub(super) db: Db,
    /// Held by every write so SQLite never sees two writers (`SQLITE_BUSY`).
    pub(super) writer: tokio::sync::Mutex<()>,
    /// Per-mailbox single flight of the syncs.
    pub(super) locks: super::locks::Locks,
    /// Mailboxes with background work (window, index, bodies) running, so one is never started twice.
    pub(super) backfilling: std::sync::Mutex<std::collections::HashSet<String>>,
    /// Cancelled when the account's cache is wiped or the store is dropped.
    pub(super) cancel: tokio_util::sync::CancellationToken,
    /// Foreground requests in flight; background work yields to them.
    pub(super) gate: std::sync::Arc<super::gate::Gate>,
    /// Eviction ran in this process.
    pub(super) evicted: std::sync::atomic::AtomicBool,
}

/// Why an existing file cannot be used as it is.
#[derive(Debug)]
enum Unusable {
    /// Wrong format version, or a database of another account.
    Mismatch,
    /// Unreadable or not a database at all.
    Broken(anyhow::Error),
}

impl From<anyhow::Error> for Unusable {
    fn from(e: anyhow::Error) -> Self {
        Self::Broken(e)
    }
}

async fn build(path: &Path) -> anyhow::Result<Db> {
    let db = Db::builder()
        .models(toasty::models!(Meta, FolderRow, MailboxState, MessageRow, ThreadRow, OpenedMessage, MemberRow, MemberIndex))
        .max_pool_size(POOL_SIZE)
        .build(Sqlite::open(path))
        .await
        .context("open the cache")?;
    Ok(db)
}

/// Runs a pragma that answers with one integer column.
async fn pragma_int(db: &mut Db, sql: &str) -> anyhow::Result<i64> {
    let rows = toasty::sql::query(sql).exec(db).await.context("pragma")?;
    let first = rows.first().and_then(|r| match r {
        toasty::stmt::Value::Record(r) => r.first().cloned(),
        _ => None,
    });
    match first {
        Some(toasty::stmt::Value::I64(n)) => Ok(n),
        Some(toasty::stmt::Value::I32(n)) => Ok(i64::from(n)),
        other => anyhow::bail!("unexpected pragma answer: {other:?}"),
    }
}

async fn run(db: &mut Db, sql: &str) -> anyhow::Result<()> {
    toasty::sql::statement(sql).exec(db).await.context("statement")?;
    Ok(())
}

impl Store {
    /// Opens the account's cache, creating it, or deleting and recreating it
    /// when it is unusable: a cache is never worth a failure.
    pub async fn open(path: &Path, email: &str) -> anyhow::Result<Store> {
        if let Some(dir) = path.parent() {
            auth::ensure_private_dir(dir).context("create the cache directory")?;
        }
        precreate(path)?;

        match Self::try_open(path, email).await {
            Ok(s) => Ok(s),
            Err(why) => {
                // NOTE: only the kind of problem is logged, never file contents.
                tracing::warn!(reason = ?matches!(why, Unusable::Mismatch), "cache file unusable, rebuilding");
                paths::remove_files(path).context("remove the unusable cache")?;
                precreate(path)?;
                Self::try_open(path, email).await.map_err(|e| match e {
                    Unusable::Broken(e) => e,
                    Unusable::Mismatch => anyhow::anyhow!("fresh cache rejected"),
                })
            }
        }
    }

    async fn try_open(path: &Path, email: &str) -> Result<Store, Unusable> {
        let mut db = build(path).await?;
        let version = pragma_int(&mut db, "PRAGMA user_version").await?;

        if version == 0 {
            // An empty file. auto_vacuum only applies before the first table.
            run(&mut db, "PRAGMA auto_vacuum = INCREMENTAL").await?;
            db.push_schema().await.context("create the tables")?;
            Meta::create().key("email").value(email.to_lowercase()).exec(&mut db).await.context("stamp")?;
            Meta::create().key("created_at").value(super::now().to_string()).exec(&mut db).await.context("stamp")?;
            run(&mut db, &format!("PRAGMA user_version = {FORMAT_VERSION}")).await?;
        } else if version != i64::from(FORMAT_VERSION) {
            return Err(Unusable::Mismatch);
        } else {
            if !super::schema::matches(&mut db).await? {
                return Err(Unusable::Mismatch);
            }
            let owner = Meta::filter(Meta::fields().key().eq("email")).exec(&mut db).await.context("read owner")?;
            if owner.first().map(|m| m.value.as_str()) != Some(email.to_lowercase().as_str()) {
                return Err(Unusable::Mismatch);
            }
        }

        // Persistent in the file; readers no longer block the writer.
        let mode = pragma_text(&mut db, "PRAGMA journal_mode = WAL").await?;
        tracing::debug!(%mode, "cache journal mode");
        Ok(Store {
            db,
            writer: tokio::sync::Mutex::new(()),
            locks: Default::default(),
            backfilling: Default::default(),
            cancel: Default::default(),
            gate: Default::default(),
            evicted: Default::default(),
        })
    }

    /// A handle for one operation (cheap: shares the pool).
    pub(super) fn db(&self) -> Db {
        self.db.clone()
    }

    /// Runs a text pragma on the store, for tests and diagnostics.
    #[cfg(test)]
    pub(super) async fn pragma_str(&self, sql: &str) -> anyhow::Result<String> {
        pragma_text(&mut self.db(), sql).await
    }

    /// Runs an integer pragma on the store, for tests and diagnostics.
    #[cfg(test)]
    pub(super) async fn pragma(&self, sql: &str) -> anyhow::Result<i64> {
        pragma_int(&mut self.db(), sql).await
    }
}

/// Runs a pragma that answers with one text column (`journal_mode`).
async fn pragma_text(db: &mut Db, sql: &str) -> anyhow::Result<String> {
    let rows = toasty::sql::query(sql).exec(db).await.context("pragma")?;
    match rows.first() {
        Some(toasty::stmt::Value::Record(r)) => match r.first() {
            Some(toasty::stmt::Value::String(s)) => Ok(s.clone()),
            other => anyhow::bail!("unexpected pragma answer: {other:?}"),
        },
        other => anyhow::bail!("unexpected pragma answer: {other:?}"),
    }
}

/// Creates the file with mode 0600 before SQLite does (it would use the umask).
fn precreate(path: &Path) -> anyhow::Result<()> {
    std::fs::OpenOptions::new().create(true).append(true).mode(0o600).open(path).context("create the cache file")?;
    Ok(())
}
