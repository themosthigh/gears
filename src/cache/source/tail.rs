// DUMMY
//! Keeps what the server returned below the window.

use super::CachedSource;
use crate::auth::Account;
use crate::cache::plan::Scope;
use crate::cache::sync_steps::{commit_chunk, fetch_chunk};
use crate::cache::{Store, now};
use crate::mail::{MessageSummary, split_id};

impl CachedSource {
    /// Writes the rows of a page the server answered below the floor. A page
    /// of a default query that starts exactly at the floor is contiguous with
    /// the window, so the floor moves down to it; any other page is stored as
    /// extra rows below the floor (never served until the floor reaches them).
    pub(super) async fn remember_tail(&self, store: &Store, acct: &Account, mailbox: &str, sc: &Scope, at: u32, items: &[MessageSummary]) {
        let uids: Vec<u32> = items.iter().filter_map(|m| split_id(&m.id)).filter(|(b, _)| *b == mailbox).map(|(_, u)| u).collect();
        if uids.is_empty() {
            return;
        }
        let chunk = match fetch_chunk(self.sync.as_ref(), acct, mailbox, &uids, true).await {
            Ok(c) => c,
            Err(e) => {
                tracing::debug!(error = %e, "tail not saved");
                return;
            }
        };

        let slot = store.locks.slot(mailbox);
        let _flight = slot.lock().await;
        let Ok(Some(mut st)) = store.state(mailbox).await else { return };

        if sc.claims_window && st.floor_uid == at {
            st.floor_uid = uids.iter().copied().min().unwrap_or(at);
            st.complete = false;
            st.touched_at = now();
        }
        if let Err(e) = commit_chunk(store, &chunk.rows, &st, None, &acct.email).await {
            tracing::warn!(error = %e, "could not save the tail");
        }
    }
}
