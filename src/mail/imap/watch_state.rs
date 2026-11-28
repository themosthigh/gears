// DUMMY
//! When to give up on IDLE and poll instead, as a plain state machine so the
//! rules can be tested without a server or a clock.

use std::time::{Duration, Instant};

/// Consecutive failed waits before the mailbox falls back to polling.
const FAILURES_BEFORE_POLLING: u32 = 3;

/// How long polling lasts before IDLE gets another chance.
const POLL_FALLBACK: Duration = Duration::from_secs(10 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Idle,
    Poll,
}

/// The health of the IDLE of one mailbox.
#[derive(Debug, Default)]
pub struct Health {
    failures: u32,
    polling_until: Option<Instant>,
    /// The server lacks IDLE: polling for as long as the process runs.
    unsupported: bool,
}

impl Health {
    /// How the next wait runs. The end of a polling spell gives IDLE a fresh start.
    pub fn mode(&mut self, now: Instant) -> Mode {
        if self.unsupported {
            return Mode::Poll;
        }
        match self.polling_until {
            Some(until) if now < until => Mode::Poll,
            Some(_) => {
                self.polling_until = None;
                self.failures = 0;
                Mode::Idle
            }
            None => Mode::Idle,
        }
    }

    pub fn succeeded(&mut self) {
        self.failures = 0;
    }

    /// A wait failed; true when that was the last straw and polling starts.
    pub fn failed(&mut self, now: Instant) -> bool {
        self.failures += 1;
        let give_up = self.failures >= FAILURES_BEFORE_POLLING;
        if give_up {
            self.polling_until = Some(now + POLL_FALLBACK);
        }
        give_up
    }

    pub fn unsupported(&mut self) {
        self.unsupported = true;
    }
}

#[cfg(test)]
#[path = "watch_state_tests.rs"]
mod tests;
