// DUMMY
//! Saves the bodies of the newest messages before the user opens them, so
//! the reader shows them instantly instead of waiting for the server.
//!
//! No second IMAP session exists, so like the backfill this shares the
//! account's one session politely: one message per call (a foreground
//! request waits for at most the call in flight), a pause between calls, and
//! it stops for good at the first network error.

use std::time::{Duration, Instant};

use crate::auth::Account;
use crate::mail::{MailError, MailboxSync, message_id};

use super::store::Store;
use super::{BODY_BUDGET, ms};

/// Newest messages whose bodies are saved first.
pub const PREFETCH_FIRST: usize = 50;
/// Newest messages of a window whose bodies are saved ahead of time when idle.
pub const PREFETCH_COUNT: usize = 150;

/// What a run did, for the log and the tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// Messages fetched and kept.
    pub saved: usize,
    /// Left out: already kept, too large, or gone from the server.
    pub skipped: usize,
}

/// Fetches the missing bodies among the newest `count` rows of the window,
/// newest first. Public for the tests.
pub async fn run(store: &Store, remote: &dyn MailboxSync, acct: &Account, mailbox: &str, pace: Duration, count: usize) -> anyhow::Result<Progress> {
    let began = Instant::now();
    let mut done = Progress::default();
    let Some(start) = store.state(mailbox).await? else { return Ok(done) };

    // NOTE: past half the budget the eviction would start dropping what this saves.
    if store.bodies_size().await? >= BODY_BUDGET / 2 {
        return Ok(done);
    }

    for (uid, thrid) in store.lacking_bodies(mailbox, start.floor_uid, count).await? {
        if store.cancel.is_cancelled() {
            break;
        }
        // An earlier message of the same conversation may have covered this one.
        if store.has_body(mailbox, uid, thrid).await? {
            done.skipped += 1;
            continue;
        }

        store.gate.yield_to_foreground().await;
        match remote.fetch_message(acct, &message_id(mailbox, uid)).await {
            Ok(m) => {
                // A sync that renumbered the mailbox meanwhile makes this UID someone else's.
                if store.state(mailbox).await?.is_none_or(|s| s.uid_validity != start.uid_validity) {
                    break;
                }
                if store.save_prefetched(mailbox, uid, thrid, &m).await? {
                    done.saved += 1;
                } else {
                    done.skipped += 1;
                }
            }
            Err(e @ MailError::Network(_)) => {
                tracing::debug!(target: "gears::cache", saved = done.saved, ms = ms(began), "prefetch interrupted");
                return Err(e.into());
            }
            // Expunged since the sync, or unreadable: not worth stopping for.
            Err(_) => done.skipped += 1,
        }
        tokio::time::sleep(pace).await;
    }

    tracing::debug!(target: "gears::cache", saved = done.saved, skipped = done.skipped, ms = ms(began), "prefetch finished");
    Ok(done)
}
