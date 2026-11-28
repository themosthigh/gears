// DUMMY
//! Push for the IMAP source: IDLE on a dedicated connection per watched
//! mailbox, with polling as the fallback.
//!
//! WARN: nothing here goes through the pool (see `session::idle`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::ImapSource;
use super::session::{IdleError, Idler, REIDLE_AFTER};
use super::watch_state::{Health, Mode};
use crate::auth::Account;
use crate::mail::{Change, MailError, POLL_INTERVAL};

struct Entry {
    idler: Idler,
    health: Health,
}

/// The idlers of the process, one per (account, mailbox).
#[derive(Default)]
pub struct Idlers {
    // NOTE: the async mutex is held for a whole wait, so two watchers of the
    // same mailbox (a view re-opened quickly) queue instead of sharing a connection.
    map: Mutex<HashMap<(String, String), Arc<tokio::sync::Mutex<Entry>>>>,
}

impl Idlers {
    fn entry(&self, acct: &Account, mailbox: &str) -> Arc<tokio::sync::Mutex<Entry>> {
        let mut map = self.map.lock().expect("idlers poisoned");
        let key = (acct.email.clone(), mailbox.to_string());
        map.entry(key)
            .or_insert_with(|| {
                let idler = Idler::new(acct.clone(), mailbox.to_string());
                Arc::new(tokio::sync::Mutex::new(Entry { idler, health: Health::default() }))
            })
            .clone()
    }
}

impl ImapSource {
    /// Blocks until the server announces a change in `mailbox`, or `timeout`
    /// (at most [`REIDLE_AFTER`]) passes. While IDLE is failing or missing it
    /// polls instead: it waits a [`POLL_INTERVAL`] and says nothing is known.
    pub(super) async fn wait_for_change_impl(&self, acct: &Account, mailbox: &str, timeout: Duration) -> Result<Change, MailError> {
        let entry = self.idlers.entry(acct, mailbox);
        let mut e = entry.lock().await;

        if e.health.mode(Instant::now()) == Mode::Poll {
            return Ok(poll(timeout).await);
        }
        match e.idler.wait(timeout.min(REIDLE_AFTER)).await {
            Ok(change) => {
                e.health.succeeded();
                Ok(change)
            }
            Err(IdleError::Unsupported) => {
                tracing::debug!(target: "gears::cache", "the server has no IDLE, polling");
                e.health.unsupported();
                Ok(poll(timeout).await)
            }
            Err(IdleError::Failed(err)) => {
                let polling = e.health.failed(Instant::now());
                tracing::debug!(target: "gears::cache", polling, "idle failed");
                Err(err)
            }
        }
    }
}

async fn poll(timeout: Duration) -> Change {
    tokio::time::sleep(timeout.min(POLL_INTERVAL)).await;
    Change::Timeout
}
