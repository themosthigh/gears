//! What a bulk change did, id by id, so the UI can roll back only the rows
//! that failed and can undo a move exactly.

use std::collections::HashMap;

use super::MailError;

/// UIDVALIDITY the cache knows per raw mailbox name. A write to a mailbox
/// whose server value differs is refused: its UIDs were renumbered, so the
/// ids the UI holds may now name other messages.
pub type Validity = HashMap<String, u32>;

/// One id the server accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moved {
    /// The id the caller passed in.
    pub from: String,
    /// Where the message lives now. `None` when the change did not move it
    /// (flags) or when the new UID could not be learned.
    // NOTE: UIDs change after a move; Undo must use this, never `from`.
    pub to: Option<String>,
    /// The message is still in `from` afterwards (flags, a copy that adds a
    /// label, dropping the Inbox label while in All Mail).
    pub stays: bool,
}

/// Outcome per id; `done` and `failed` together cover every id passed in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ApplyReport {
    pub done: Vec<Moved>,
    pub failed: Vec<(String, MailError)>,
}

impl ApplyReport {
    /// Every id accepted, nothing moved (sources without mappings).
    pub fn all_done(ids: &[String]) -> Self {
        Self { done: ids.iter().map(|id| Moved { from: id.clone(), to: None, stays: false }).collect(), failed: vec![] }
    }

    pub fn failed_ids(&self) -> Vec<String> {
        self.failed.iter().map(|(id, _)| id.clone()).collect()
    }

    /// `Ok` when nothing failed; otherwise the first failure.
    pub fn into_result(self) -> anyhow::Result<()> {
        match self.failed.into_iter().next() {
            Some((_, e)) => Err(e.into()),
            None => Ok(()),
        }
    }
}
