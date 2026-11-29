//! The refresh button's two faces (the icon, and a spinner) and when each shows.
//!
//! The spinner starts at once on a click or a reported reload, stays for at
//! least [`MIN_SHOWN`] so an instant (cached) reload is still visible, and ends
//! when the list says it is done. [`GIVE_UP`] is the fallback that makes it
//! impossible to stay spinning for good.

use std::time::Duration;

/// Shortest time the spinner stays up.
pub const MIN_SHOWN: Duration = Duration::from_millis(600);
/// Longest time it can stay up whatever the list says.
pub const GIVE_UP: Duration = Duration::from_secs(30);

/// Pure state behind the button; the component only sets timers for it.
#[derive(Debug, Default)]
pub struct Spin {
    shown: bool,
    list_busy: bool,
    min_passed: bool,
    /// Bumped on every start and reset, so late timers of an older spin do nothing.
    epoch: u64,
}

impl Spin {
    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Shows the spinner now; returns the generation the timers must carry.
    pub fn start(&mut self) -> u64 {
        self.shown = true;
        self.min_passed = false;
        self.epoch += 1;
        self.epoch
    }

    /// The list started or stopped a reload; true reports start a spin on their own.
    pub fn list(&mut self, busy: bool) -> Option<u64> {
        self.list_busy = busy;
        let started = (busy && !self.shown).then(|| self.start());
        self.settle();
        started
    }

    /// [`MIN_SHOWN`] elapsed for spin `epoch`.
    pub fn min_elapsed(&mut self, epoch: u64) {
        if epoch == self.epoch {
            self.min_passed = true;
            self.settle();
        }
    }

    /// [`GIVE_UP`] elapsed for spin `epoch`: stops whatever the list says.
    pub fn give_up(&mut self, epoch: u64) {
        if epoch == self.epoch {
            self.reset();
        }
    }

    /// Account or view change: forget everything; the list reports anew.
    pub fn reset(&mut self) {
        *self = Spin { epoch: self.epoch + 1, ..Spin::default() };
    }

    fn settle(&mut self) {
        if self.shown && self.min_passed && !self.list_busy {
            self.shown = false;
        }
    }
}

/// Page of the button's stack for the loading state.
pub(super) fn page(refreshing: bool) -> &'static str {
    if refreshing { "busy" } else { "idle" }
}

pub(super) fn tip(refreshing: bool) -> &'static str {
    if refreshing { "Refreshing\u{2026}" } else { "Refresh" }
}

#[cfg(test)]
#[path = "refresh_tests.rs"]
mod tests;
