// DUMMY
//! What the server's first page changes about the saved rows on screen.
//!
//! The saved page is nearly always still right, so the list is only touched
//! when this finds a difference; an identical page leaves the rows, the
//! scroll position and the selection exactly as they are.

use crate::mail::MessageSummary;

/// Differences between the rows shown and the page the server answered.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Delta {
    /// Ids that are new.
    pub added: Vec<String>,
    /// Ids that left the page.
    pub removed: Vec<String>,
    /// Ids on both sides whose content (flags, snippet, counts) differs.
    pub changed: Vec<String>,
}

impl Delta {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

/// Compares by id. Order is part of the answer: a page with the same rows in
/// another order is reported as every row changed, so it is applied.
pub fn diff(old: &[MessageSummary], new: &[MessageSummary]) -> Delta {
    let mut d = Delta::default();

    for n in new {
        match old.iter().find(|o| o.id == n.id) {
            None => d.added.push(n.id.clone()),
            Some(o) if o != n => d.changed.push(n.id.clone()),
            Some(_) => {}
        }
    }
    d.removed = old.iter().filter(|o| !new.iter().any(|n| n.id == o.id)).map(|o| o.id.clone()).collect();

    let common = |rows: &[MessageSummary], other: &[MessageSummary]| -> Vec<String> {
        rows.iter().filter(|r| other.iter().any(|o| o.id == r.id)).map(|r| r.id.clone()).collect()
    };
    if common(old, new) != common(new, old) {
        d.changed = new.iter().map(|n| n.id.clone()).collect();
    }
    d
}

#[cfg(test)]
#[path = "first_page_tests.rs"]
mod tests;
