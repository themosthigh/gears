// DUMMY
//! Stage timings for `GEARS_LOG=gears::cache=debug`: milliseconds and counts
//! only, never message content.

use std::time::{Duration, Instant};

/// A stopwatch that logs the time since its previous lap.
pub struct Lap {
    what: &'static str,
    last: Instant,
}

impl Lap {
    pub fn new(what: &'static str) -> Self {
        Self { what, last: Instant::now() }
    }

    /// Logs `stage` with how long it took and how many items it dealt with.
    /// A stage over 100 ms is a warning: something waited.
    pub fn stage(&mut self, stage: &'static str, count: usize) {
        let took = self.last.elapsed();
        self.last = Instant::now();
        let ms = took.as_millis() as u64;
        if took > Duration::from_millis(100) {
            tracing::warn!(target: "gears::cache", what = self.what, stage, count, ms, "slow stage");
        } else {
            tracing::debug!(target: "gears::cache", what = self.what, stage, count, ms, "stage");
        }
    }
}
