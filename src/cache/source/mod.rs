// DUMMY
//! `CachedSource`: a `MailSource` that serves from the cache first and keeps
//! it in step with the server it wraps.
//!
//! WARN: no path from here reaches the server except through the wrapped
//! source and the `MailboxSync` observer. `send` is delegated untouched;
//! `send_message` files the sent copy in the cache only after it succeeded.
//! `apply` goes to the wrapped source first; only when the server accepted it
//! does `write_through` patch the saved rows, so a refused change (a
//! read-only source, an offline server) never touches the database.

mod list;
pub(super) mod live;
mod read;
mod refresh;
mod sent;
mod sidebar;
mod tail;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures::stream::BoxStream;

use super::backfill;
use super::write_through;
use super::hub::CacheHub;
use super::store::Store;
use crate::auth::Account;
use crate::mail::{ApplyReport, Validity, BulkAction, Caps, Folder, MailQuery, MailSource, MailboxSync, Message, Outgoing, MessageSummary, Page, PageRequest, ThreadMessage};

pub struct CachedSource {
    inner: Arc<dyn MailSource>,
    sync: Arc<dyn MailboxSync>,
    hub: Arc<CacheHub>,
    /// Pause between backfill chunks.
    pace: Duration,
    /// How long a first page waits for the sync before using saved mail.
    sync_timeout: Duration,
    /// The longest one live wait stays silent (see `live::LIVE_WAIT`).
    live_wait: Duration,
}

impl CachedSource {
    pub fn new(inner: Arc<dyn MailSource>, sync: Arc<dyn MailboxSync>, hub: Arc<CacheHub>) -> Self {
        Self { inner, sync, hub, pace: backfill::PACE, sync_timeout: super::sync::SYNC_TIMEOUT, live_wait: live::LIVE_WAIT }
    }

    #[cfg(test)]
    pub fn with_pace(mut self, pace: Duration) -> Self {
        self.pace = pace;
        self
    }

    #[cfg(test)]
    pub fn with_sync_timeout(mut self, timeout: Duration) -> Self {
        self.sync_timeout = timeout;
        self
    }

    #[cfg(test)]
    pub fn with_live_wait(mut self, wait: Duration) -> Self {
        self.live_wait = wait;
        self
    }

    /// The account's store. A cache that cannot open is logged and skipped:
    /// the source then behaves like the one it wraps.
    async fn store(&self, acct: &Account) -> Option<Arc<Store>> {
        match self.hub.store(acct).await {
            Ok(s) => Some(s),
            Err(e) => {
                tracing::warn!(error = %e, "cache unavailable");
                None
            }
        }
    }
}

#[async_trait]
impl MailSource for CachedSource {
    async fn folders(&self, acct: &Account) -> anyhow::Result<Vec<Folder>> {
        self.folders_through(acct).await
    }

    async fn unread_counts(&self, acct: &Account) -> anyhow::Result<HashMap<String, u32>> {
        self.counts_through(acct).await
    }

    async fn messages(&self, acct: &Account, folder: &str, page: PageRequest, query: MailQuery) -> anyhow::Result<Page<MessageSummary>> {
        self.page_through(acct, folder, page, query).await
    }

    async fn apply(&self, acct: &Account, ids: &[String], action: &BulkAction) -> anyhow::Result<()> {
        self.apply_report(acct, ids, action, &Validity::new()).await?.into_result()
    }

    async fn apply_report(&self, acct: &Account, ids: &[String], action: &BulkAction, guard: &Validity) -> anyhow::Result<ApplyReport> {
        let store = self.store(acct).await;

        // The UIDVALIDITY the cache holds per mailbox; the source refuses to write on a mismatch.
        let mut known = Validity::new();
        if let Some(store) = &store {
            for mailbox in ids.iter().filter_map(|id| crate::mail::split_id(id)).map(|(m, _)| m).collect::<std::collections::BTreeSet<_>>() {
                if let Ok(Some(state)) = store.state(mailbox).await {
                    known.insert(mailbox.to_string(), state.uid_validity);
                }
            }
        }
        known.extend(guard.iter().map(|(k, v)| (k.clone(), *v)));

        let report = self.inner.apply_report(acct, ids, action, &known).await?;

        // NOTE: the server already has the change; a cache that cannot follow
        // is only stale until the next sync, so it is logged, not failed.
        if let Some(store) = store
            && let Err(e) = write_through::applied(&store, &report, action, &acct.email).await
        {
            tracing::warn!(error = %e, "could not patch the saved rows");
        }
        Ok(report)
    }

    async fn send(&self, acct: &Account, message_id: &str, body: &str) -> anyhow::Result<ThreadMessage> {
        self.inner.send(acct, message_id, body).await
    }

    async fn send_message(&self, acct: &Account, out: Outgoing) -> anyhow::Result<ThreadMessage> {
        let thread_of = out.thread_of.clone();

        // `?` first: a refused send never reaches the cache.
        let sent = self.inner.send_message(acct, out).await?;
        self.remember_sent(acct, thread_of.as_deref(), &sent).await;
        Ok(sent)
    }

    async fn message(&self, acct: &Account, id: &str) -> anyhow::Result<Message> {
        self.message_through(acct, id).await
    }

    /// NOTE: attachment bytes are not saved yet; the wrapped source serves them.
    // TODO: keep opened attachments under the cache dir, evictable.
    async fn attachment(&self, acct: &Account, message_id: &str, attachment_id: &str) -> anyhow::Result<Vec<u8>> {
        self.inner.attachment(acct, message_id, attachment_id).await
    }

    async fn cached_folders(&self, acct: &Account) -> Option<Vec<Folder>> {
        self.saved_folders(acct).await
    }

    async fn cached_unread_counts(&self, acct: &Account) -> Option<HashMap<String, u32>> {
        let folders = self.saved_folders(acct).await?;
        Some(folders.into_iter().map(|f| (f.id, f.unread)).collect())
    }

    async fn cached_messages(&self, acct: &Account, folder: &str, page: PageRequest, query: MailQuery) -> Option<Page<MessageSummary>> {
        self.saved_page(acct, folder, page, query).await
    }

    async fn cached_message(&self, acct: &Account, id: &str) -> Option<Message> {
        self.saved_message(acct, id).await
    }

    fn capabilities(&self) -> Caps {
        self.inner.capabilities()
    }

    fn server_side_filters(&self) -> bool {
        self.inner.server_side_filters()
    }

    async fn watch(&self, acct: &Account, folder: &str) -> Option<BoxStream<'static, ()>> {
        match self.watch_through(acct, folder).await {
            Some(ticks) => Some(ticks),
            None => self.inner.watch(acct, folder).await,
        }
    }
}
