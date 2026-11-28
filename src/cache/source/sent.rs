//! Files a message that was just sent under its conversation in the cache.

use super::CachedSource;
use crate::auth::Account;
use crate::mail::{ThreadMessage, split_id};

impl CachedSource {
    /// Appends `sent` to the saved copy of the message it answered, so the
    /// conversation reads the same offline and before the next sync.
    ///
    /// WARN: call this only after the wrapped source delivered the message;
    /// a failed send must leave the cache exactly as it was.
    // NOTE: nothing to do when the answered message was never opened (no
    // saved copy): the next sync brings the real one. A cache that cannot
    // follow is logged, never failed, because the mail is already gone.
    pub(super) async fn remember_sent(&self, acct: &Account, thread_of: Option<&str>, sent: &ThreadMessage) {
        let Some((mailbox, uid)) = thread_of.and_then(split_id) else { return };
        let Some(store) = self.store(acct).await else { return };

        let result: anyhow::Result<()> = async {
            let Some(mut saved) = store.saved_message(mailbox, uid).await? else { return Ok(()) };
            if saved.thread.iter().any(|m| m.id == sent.id) {
                return Ok(());
            }
            saved.thread.push(sent.clone());
            saved.summary.thread_count = saved.thread.len();

            // The row keeps the conversation id the body is looked up by.
            let thrid = store.row(mailbox, uid).await?.and_then(|r| r.thrid);
            store.save_message(mailbox, uid, thrid, &saved).await?;
            Ok(())
        }
        .await;

        if let Err(e) = result {
            tracing::warn!(error = %e, "could not file the sent message");
        }
    }
}
