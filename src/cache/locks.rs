// DUMMY
//! Single flight per mailbox: one sync runs, the others wait and reuse it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// When a sync of the mailbox last finished (in this process).
#[derive(Default)]
pub struct Flight {
    pub finished: Option<Instant>,
}

type Slot = Arc<tokio::sync::Mutex<Flight>>;

#[derive(Default)]
pub struct Locks {
    slots: Mutex<HashMap<String, Slot>>,
}

impl Locks {
    pub fn slot(&self, mailbox: &str) -> Slot {
        self.slots.lock().expect("sync locks poisoned").entry(mailbox.to_string()).or_default().clone()
    }
}
