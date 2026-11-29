//! A Message-ID that survives a retry: a send that failed after the server
//! took the message (a timeout before the answer) is sent again with the same
//! id, so the server sees one message. Changed content is a new message.

use std::hash::{DefaultHasher, Hash, Hasher};

/// What a message is made of, as one number.
pub fn fingerprint(parts: &[&str]) -> u64 {
    let mut h = DefaultHasher::new();
    // NOTE: the length prefix keeps ("ab", "c") and ("a", "bc") apart.
    parts.iter().for_each(|p| (p.len(), p).hash(&mut h));
    h.finish()
}

#[derive(Debug, Default)]
pub struct StableId(Option<(u64, String)>);

impl StableId {
    /// The id kept for `print`, else a new one from `make` (which replaces it).
    pub fn get(&mut self, print: u64, make: impl FnOnce() -> String) -> String {
        match &self.0 {
            Some((p, id)) if *p == print => id.clone(),
            _ => {
                let id = make();
                self.0 = Some((print, id.clone()));
                id
            }
        }
    }

    /// Delivered: the next message is a new one with its own id.
    pub fn clear(&mut self) {
        self.0 = None;
    }
}

#[cfg(test)]
#[path = "retry_tests.rs"]
mod tests;
