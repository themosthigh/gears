// DUMMY
//! Live mail: ticks for the UI whenever the cache learned of a change.
//!
//! The loop waits for the server to say something (`MailboxSync::wait_for_change`:
//! IDLE where the server has it, a timer where it does not), brings the cache
//! up to date with the cheap incremental sync, and only then ticks, so the UI
//! reads the new rows from the cache without touching the network.

use std::sync::Arc;
use std::time::Duration;

use futures::stream::{self, BoxStream, StreamExt};

use super::CachedSource;
use crate::auth::Account;
use crate::cache::sync::{Freshness, light_sync};
use crate::cache::{Store, plan};
use crate::mail::{MailQuery, MailboxSync};

/// The longest one wait may stay silent. Gmail drops an IDLE after about 29
/// minutes, so IDLE sources re-issue theirs well before.
pub(super) const LIVE_WAIT: Duration = Duration::from_secs(9 * 60);

const BACKOFF_START: Duration = Duration::from_secs(2);
const BACKOFF_CAP: Duration = Duration::from_secs(60);

/// The pause after a failed round that followed a pause of `current`: doubles, up to `cap`.
pub(in crate::cache) fn next_backoff(current: Duration, cap: Duration) -> Duration {
    current.saturating_mul(2).min(cap)
}

/// What a tick compares: `uid_next` and the message count of the saved state.
type Mark = Option<(u32, u32)>;

async fn mark(store: &Store, mailbox: &str) -> Mark {
    let st = store.state(mailbox).await.ok().flatten()?;
    Some((st.uid_next, st.exists_count))
}

struct Watch {
    store: Arc<Store>,
    sync: Arc<dyn MailboxSync>,
    acct: Account,
    mailbox: String,
    wait: Duration,
    /// Pause after a failed round; reset by a good one.
    backoff: Duration,
    start: Duration,
    /// The state the last tick (or the start) reported.
    known: Mark,
}

impl Watch {
    /// Runs rounds until one finds the mailbox moved; `None` once the store is
    /// cancelled (account wiped or dropped).
    async fn next_tick(&mut self) -> Option<()> {
        let cancel = self.store.cancel.clone();
        loop {
            tokio::select! {
                _ = cancel.cancelled() => return None,
                moved = self.round() => if moved { return Some(()) },
            }
        }
    }

    /// One wait and one sync; true when the sync moved `uid_next` or the count.
    async fn round(&mut self) -> bool {
        let change = match self.sync.wait_for_change(&self.acct, &self.mailbox, self.wait).await {
            Ok(c) => c,
            Err(e) => return self.failed(&e.to_string()).await,
        };

        // NOTE: background work yields while the sync runs, like for a page the user asked for.
        let synced = {
            let _foreground = self.store.gate.enter();
            light_sync(&self.store, self.sync.as_ref(), &self.acct, &self.mailbox, Freshness::Refresh).await
        };
        if let Err(e) = synced {
            return self.failed(&e.to_string()).await;
        }
        self.backoff = self.start;

        let now = mark(&self.store, &self.mailbox).await;
        let moved = now != self.known;
        tracing::debug!(target: "gears::cache", ?change, moved, "live round");
        self.known = now;
        moved
    }

    async fn failed(&mut self, why: &str) -> bool {
        tracing::debug!(target: "gears::cache", error = why, backoff_ms = self.backoff.as_millis() as u64, "live round failed");
        tokio::time::sleep(self.backoff).await;
        self.backoff = next_backoff(self.backoff, BACKOFF_CAP);
        false
    }
}

impl CachedSource {
    /// The stream of ticks of the mailbox behind `folder`, or `None` when the
    /// cache cannot say which mailbox that is (then the wrapped source decides).
    pub(super) async fn watch_through(&self, acct: &Account, folder: &str) -> Option<BoxStream<'static, ()>> {
        // NOTE: only the base view matters here; Today and Starred live in All Mail.
        let scope = plan::scope(folder, &MailQuery::default(), 0)?;
        let store = self.store(acct).await?;
        let mailbox = self.mailbox_for(&store, acct, &scope.base).await?;

        let start = self.live_wait.min(BACKOFF_START);
        let known = mark(&store, &mailbox).await;
        let watch = Watch { store, sync: self.sync.clone(), acct: acct.clone(), mailbox, wait: self.live_wait, backoff: start, start, known };

        Some(stream::unfold(watch, |mut w| async move { w.next_tick().await.map(|()| ((), w)) }).boxed())
    }
}
