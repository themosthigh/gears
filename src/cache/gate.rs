// DUMMY
//! Foreground first: background work (backfill, prefetch) waits while a
//! request the user is looking at is being served.
//!
//! The account has one IMAP session, so a background call in flight delays a
//! foreground one by at most that call. This gate keeps the background from
//! STARTING a call while a foreground request is active, so the queue in
//! front of the session never holds more than one background operation.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::Notify;

/// A background task never waits longer than this for the foreground to
/// finish (a hung request must not stop the backfill forever).
const MAX_WAIT: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct Gate {
    active: AtomicUsize,
    idle: Notify,
}

/// Held while a foreground request runs.
pub struct Foreground(Arc<Gate>);

impl Gate {
    pub fn enter(self: &Arc<Self>) -> Foreground {
        self.active.fetch_add(1, Ordering::SeqCst);
        Foreground(self.clone())
    }

    pub fn busy(&self) -> bool {
        self.active.load(Ordering::SeqCst) > 0
    }

    /// Returns once no foreground request is active (or after [`MAX_WAIT`]).
    /// Never holds a lock or a connection while waiting.
    pub async fn yield_to_foreground(&self) {
        let began = Instant::now();
        while self.busy() && began.elapsed() < MAX_WAIT {
            // NOTE: created before the check, so a release in between still wakes it.
            let woken = self.idle.notified();
            if !self.busy() {
                break;
            }
            let _ = tokio::time::timeout(MAX_WAIT.saturating_sub(began.elapsed()), woken).await;
        }
        if began.elapsed() > Duration::from_millis(100) {
            tracing::debug!(target: "gears::cache", ms = began.elapsed().as_millis() as u64, "background waited for the foreground");
        }
    }
}

impl Drop for Foreground {
    fn drop(&mut self) {
        if self.0.active.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.0.idle.notify_waiters();
        }
    }
}
