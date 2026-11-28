// DUMMY
//! The reader's message: saved copy first, the server's answer written through.

use std::time::Instant;

use super::CachedSource;
use crate::cache::ms;
use crate::auth::Account;
use crate::mail::{Message, split_id};

impl CachedSource {
    pub(super) async fn message_through(&self, acct: &Account, id: &str) -> anyhow::Result<Message> {
        let began = Instant::now();
        // Background work yields while the reader waits for the server.
        let store = self.store(acct).await;
        let _foreground = store.as_ref().map(|s| s.gate.enter());
        let message = self.inner.message(acct, id).await?;
        tracing::debug!(target: "gears::cache", ms = ms(began), "server message");

        if let (Some((mailbox, uid)), Some(store)) = (split_id(id), store) {
            let thrid = store.row(mailbox, uid).await.ok().flatten().and_then(|r| r.thrid);
            match store.save_message(mailbox, uid, thrid, &message).await {
                Ok(true) => {}
                Ok(false) => tracing::debug!("message too large to keep"),
                Err(e) => tracing::warn!(error = %e, "could not save the message"),
            }
        }
        Ok(message)
    }

    /// The kept copy, with the flags the window knows now. A conversation
    /// kept under another message id (INBOX and All Mail number a message
    /// differently) answers for every id of it, shown as the asked-for one.
    pub(super) async fn saved_message(&self, acct: &Account, id: &str) -> Option<Message> {
        let began = Instant::now();
        let (mailbox, uid) = split_id(id)?;
        let store = self.store(acct).await?;
        let row = store.row(mailbox, uid).await.ok().flatten();

        let exact = store.saved_message(mailbox, uid).await.ok().flatten();
        let found = exact.is_some();
        let mut m = match exact {
            Some(m) => Some(m),
            None => match row.as_ref().and_then(|r| r.thrid) {
                Some(t) => store.saved_in_thread(t).await.ok().flatten().map(|mut m| {
                    m.summary.id = id.to_string();
                    m
                }),
                None => None,
            },
        };

        if let (Some(m), Some(row)) = (m.as_mut(), row) {
            m.summary.unread = row.unread;
            m.summary.starred = row.starred;
        }
        tracing::debug!(target: "gears::cache", hit = m.is_some(), exact = found, ms = ms(began), "saved message");
        m
    }
}
