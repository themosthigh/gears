// DUMMY
//! The bounded, detached sync behind a first page.

use std::sync::Arc;

use super::CachedSource;
use crate::auth::Account;
use crate::cache::sync::{Freshness, light_sync};
use crate::cache::{Store, background, evict, ms};
use crate::mail::MailError;

impl CachedSource {
    /// Syncs `mailbox`, waiting at most `sync_timeout`.
    ///
    /// The sync runs in a detached task: when the wait runs out it keeps going
    /// (and starts the background work when it finishes), and the caller is told
    /// `Stale` if saved rows exist, so the page is answered from the window.
    /// WARN: no lock or connection is held by this waiting side.
    pub(super) async fn refresh_first_page(&self, store: &Arc<Store>, acct: &Account, mailbox: &str, fresh: Freshness) -> anyhow::Result<()> {
        let began = std::time::Instant::now();
        let (store2, sync, acct2, mb, pace) = (store.clone(), self.sync.clone(), acct.clone(), mailbox.to_string(), self.pace);

        let task = tokio::spawn(async move {
            let res = light_sync(&store2, sync.as_ref(), &acct2, &mb, fresh).await;
            if res.is_ok() {
                // NOTE: the window, the index, snippets and bodies, one after the other.
                background::start(store2.clone(), sync, acct2, mb, pace);
                evict::spawn_once(store2);
            } else if let Err(e) = &res {
                tracing::debug!(target: "gears::cache", error = %e, "sync failed");
            }
            res
        });

        match tokio::time::timeout(self.sync_timeout, task).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(anyhow::anyhow!("sync task ended unexpectedly")),
            Err(_) => {
                let saved = store.state(mailbox).await.ok().flatten().is_some();
                tracing::warn!(target: "gears::cache", ms = ms(began), saved, "sync timed out, answering from saved mail");
                Err(if saved { MailError::Stale } else { MailError::Network("Gmail did not answer in time".into()) }.into())
            }
        }
    }
}
