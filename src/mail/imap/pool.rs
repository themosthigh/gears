// DUMMY
//! One reusable session per account, behind an async mutex.
//!
//! A session idle for a while is replaced before use (Gmail drops quiet
//! connections and the access token behind it expires after an hour); a
//! failed command gets one retry on a fresh connection with a new token.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::future::BoxFuture;

use super::folders::{self, FolderMap};
use super::session::ReadOnlySession;
use crate::auth::Account;
use crate::mail::MailError;

/// A session unused for this long is dropped and reopened.
const IDLE_LIMIT: Duration = Duration::from_secs(4 * 60);
/// Longest a single operation may take before the connection is given up on.
const OP_TIMEOUT: Duration = Duration::from_secs(60);

/// What an operation works with while it holds the account's session.
pub struct Ctx<'a> {
    pub session: &'a mut ReadOnlySession,
    /// Mailboxes of the account, once listed.
    pub folders: &'a mut Option<FolderMap>,
}

impl Ctx<'_> {
    /// The mailbox map, listing the account's mailboxes on first use.
    pub async fn folder_map(&mut self) -> Result<FolderMap, MailError> {
        if self.folders.is_none() {
            *self.folders = Some(self.refresh_folders().await?);
        }
        Ok(self.folders.clone().expect("just filled"))
    }

    pub async fn refresh_folders(&mut self) -> Result<FolderMap, MailError> {
        let map = folders::build(&self.session.list().await?);
        *self.folders = Some(map.clone());
        Ok(map)
    }
}

struct Slot {
    session: Option<ReadOnlySession>,
    last_used: Instant,
    folders: Option<FolderMap>,
}

#[derive(Default)]
pub struct Pool {
    slots: Mutex<HashMap<String, Arc<tokio::sync::Mutex<Slot>>>>,
}

impl Default for Slot {
    fn default() -> Self {
        Self { session: None, last_used: Instant::now(), folders: None }
    }
}

impl Pool {
    fn slot(&self, acct: &Account) -> Arc<tokio::sync::Mutex<Slot>> {
        let mut slots = self.slots.lock().expect("session pool poisoned");
        slots.entry(acct.email.clone()).or_default().clone()
    }

    /// Runs `op` on the account's session, connecting first if needed.
    pub async fn with<T>(
        &self,
        acct: &Account,
        mut op: impl for<'a> FnMut(Ctx<'a>) -> BoxFuture<'a, Result<T, MailError>>,
    ) -> Result<T, MailError> {
        let queued = Instant::now();
        let slot = self.slot(acct);
        let mut slot = slot.lock().await;
        // NOTE: a long wait here means another operation held the account's one session.
        if queued.elapsed() > Duration::from_millis(250) {
            tracing::debug!(target: "gears::imap", waited_ms = queued.elapsed().as_millis() as u64, "waited for the session");
        }

        if slot.session.is_some() && slot.last_used.elapsed() > IDLE_LIMIT {
            Self::drop_session(&mut slot).await;
        }

        let mut retried = false;
        loop {
            if slot.session.is_none() {
                slot.session = Some(ReadOnlySession::open(acct).await?);
            }

            let Slot { session, folders, .. } = &mut *slot;
            let ctx = Ctx { session: session.as_mut().expect("opened above"), folders };
            let ran = Instant::now();
            let res = match tokio::time::timeout(OP_TIMEOUT, op(ctx)).await {
                Ok(r) => r,
                Err(_) => Err(MailError::Network("the server took too long to answer".into())),
            };
            slot.last_used = Instant::now();
            if ran.elapsed() > Duration::from_secs(2) || res.is_err() {
                tracing::debug!(target: "gears::imap", ran_ms = ran.elapsed().as_millis() as u64, failed = res.is_err(), retried, "session operation");
            }

            match res {
                Err(e) if e.is_retryable() && !retried => {
                    // Reconnect (fetching a new token) and try once more.
                    retried = true;
                    Self::drop_session(&mut slot).await;
                }
                Err(e) => {
                    if e.is_retryable() {
                        Self::drop_session(&mut slot).await;
                    }
                    return Err(e);
                }
                ok => return ok,
            }
        }
    }

    async fn drop_session(slot: &mut Slot) {
        if let Some(s) = slot.session.take() {
            s.logout().await;
        }
    }
}
