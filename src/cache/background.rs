// DUMMY
//! Everything that happens after a first page is on screen, in this order:
//! the window (backfill), the membership index, the late snippets, then the
//! bodies of the newest messages. Nothing starts before the one before it is
//! done, so the user's first view never competes with bulk work for the one
//! IMAP session; and each step yields to the foreground (`gate.rs`).

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::auth::Account;
use crate::mail::{MailError, MailboxSync};

use super::store::Store;
use super::{backfill, index, ms, prefetch, snippets};

/// Starts the background work of `mailbox` unless it is running. Detached: it
/// stops by itself on the first network error and resumes at the next sync.
pub fn start(store: Arc<Store>, remote: Arc<dyn MailboxSync>, acct: Account, mailbox: String, pace: Duration) {
    let first = store.backfilling.lock().expect("background set poisoned").insert(mailbox.clone());
    if !first {
        return;
    }
    tokio::spawn(async move {
        if let Err(e) = run(&store, remote.as_ref(), &acct, &mailbox, pace).await {
            // NOTE: kinds only, never message content.
            tracing::debug!(target: "gears::cache", error = %e, "background work stopped");
        }
        store.backfilling.lock().expect("background set poisoned").remove(&mailbox);
    });
}

/// A step that failed for a reason other than the connection does not stop the next ones.
fn soft<T>(what: &'static str, res: anyhow::Result<T>) -> anyhow::Result<()> {
    match res {
        Ok(_) => Ok(()),
        Err(e) if matches!(MailError::of(&e), Some(MailError::Network(_))) => Err(e),
        Err(e) => {
            tracing::debug!(target: "gears::cache", error = %e, what, "background step failed");
            Ok(())
        }
    }
}

/// The steps in order. Public for the tests.
pub async fn run(store: &Store, remote: &dyn MailboxSync, acct: &Account, mailbox: &str, pace: Duration) -> anyhow::Result<()> {
    let began = Instant::now();
    soft("window", backfill::run(store, remote, acct, mailbox, pace).await)?;
    soft("index", index::run(store, remote, acct).await)?;
    soft("snippets", snippets::run(store, remote, acct, mailbox).await)?;

    // The newest few first: what the user is most likely to open next. More only when idle.
    soft("prefetch", prefetch::run(store, remote, acct, mailbox, pace, prefetch::PREFETCH_FIRST).await)?;
    if !store.gate.busy() {
        soft("prefetch more", prefetch::run(store, remote, acct, mailbox, pace, prefetch::PREFETCH_COUNT).await)?;
    }
    tracing::debug!(target: "gears::cache", ms = ms(began), "background work finished");
    Ok(())
}
