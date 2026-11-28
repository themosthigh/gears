// DUMMY
//! Gmail over IMAP (imap.gmail.com:993, XOAUTH2).
//!
//! NOTE: Gmail's own saved "filters" (rules) live in the Gmail API settings,
//! not in IMAP, so they cannot be read here; the list filters and search of
//! the UI are evaluated by the server with plain IMAP and `X-GM-RAW`.
//!
//! Layering: `transport` connects, `session` is the wrapper (the only way to
//! the server), `pool` keeps one session per account, `listing` and `reading`
//! are the read operations, `write` is the only place that changes mail (so
//! far: flags), the rest is pure and unit-tested.

mod body;
mod cache;
mod dates;
mod errors;
mod folders;
mod listing;
mod paging;
mod parts;
mod pool;
mod raw;
mod reading;
mod search;
mod session;
mod snippet;
mod summary;
mod sync_ops;
mod threading;
mod threads;
mod transport;
mod watch;
mod watch_state;
mod write;

#[cfg(test)]
mod fixtures;

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use futures::FutureExt;

use super::{sent_message, Mailer, Outgoing, ApplyReport, BulkAction, Caps, Validity, Folder, MailError, MailQuery, MailSource, Message, MessageSummary, Page, PageRequest, ThreadMessage};
use crate::auth::Account;
pub(crate) use dates::list_parts;
use cache::UidCache;
use listing::PageArgs;
use pool::Pool;

#[derive(Default)]
pub struct ImapSource {
    /// Sends replies; `None` when sending is not available, which `Caps::send` reports.
    mailer: Option<Mailer>,
    pool: Pool,
    // NOTE: shared, because the operations handed to the pool must own what they use.
    cache: Arc<UidCache>,
    /// Sessions that SELECT and STORE; apart from `pool`, whose sessions only EXAMINE.
    writes: Pool,
    /// IDLE connections of the live watchers; separate from the pool.
    idlers: watch::Idlers,
}

impl ImapSource {
    pub fn new() -> Self {
        Self { mailer: Some(Mailer::gmail()), ..Self::default() }
    }

    #[cfg(test)]
    fn with_mailer(mailer: Option<Mailer>) -> Self {
        Self { mailer, ..Self::default() }
    }
}

#[async_trait]
impl MailSource for ImapSource {
    async fn folders(&self, acct: &Account) -> anyhow::Result<Vec<Folder>> {
        Ok(self.pool.with(acct, |c| listing::folders(c).boxed()).await?)
    }

    async fn unread_counts(&self, acct: &Account) -> anyhow::Result<HashMap<String, u32>> {
        Ok(self.pool.with(acct, |c| listing::unread(c).boxed()).await?)
    }

    async fn messages(
        &self,
        acct: &Account,
        folder: &str,
        page: PageRequest,
        query: MailQuery,
    ) -> anyhow::Result<Page<MessageSummary>> {
        let filter = format!("{:?}", query.filter);
        let key = cache::key(&acct.email, folder, &filter, &query.text);
        let (view, me, cache) = (folder.to_string(), acct.email.clone(), self.cache.clone());

        let res = self.pool.with(acct, |c| {
            let (view, me, cache, key) = (view.clone(), me.clone(), cache.clone(), key.clone());
            let (page, query) = (page.clone(), query.clone());
            async move {
                let args = PageArgs { view: &view, page: &page, query: &query, me: &me, cache: &cache, cache_key: &key };
                listing::page(c, &args).await
            }
            .boxed()
        });
        Ok(res.await?)
    }

    async fn message(&self, acct: &Account, id: &str) -> anyhow::Result<Message> {
        let (id, me) = (id.to_string(), acct.email.clone());
        let res = self.pool.with(acct, |c| {
            let (id, me) = (id.clone(), me.clone());
            async move { reading::message(c, &id, &me).await }.boxed()
        });
        Ok(res.await?)
    }

    async fn attachment(&self, acct: &Account, message_id: &str, attachment_id: &str) -> anyhow::Result<Vec<u8>> {
        let (id, part) = (message_id.to_string(), attachment_id.to_string());
        let res = self.pool.with(acct, |c| {
            let (id, part) = (id.clone(), part.clone());
            async move { reading::attachment(c, &id, &part).await }.boxed()
        });
        Ok(res.await?)
    }

    async fn apply(&self, acct: &Account, ids: &[String], action: &BulkAction) -> anyhow::Result<()> {
        self.apply_report(acct, ids, action, &Validity::new()).await?.into_result()
    }

    async fn apply_report(&self, acct: &Account, ids: &[String], action: &BulkAction, guard: &Validity) -> anyhow::Result<ApplyReport> {
        let (ids, action, guard) = (ids.to_vec(), action.clone(), guard.clone());
        let res = self.writes.with(acct, |mut c| {
            let (ids, action, guard) = (ids.clone(), action.clone(), guard.clone());
            async move {
                // NOTE: a bad batch is refused before any connection work when it needs no folder map.
                let map = c.folder_map().await?;
                write::run(c.session, &ids, &action, &map, &guard).await
            }
            .boxed()
        });
        Ok(res.await?)
    }

    async fn send(&self, _: &Account, _: &str, _: &str) -> anyhow::Result<ThreadMessage> {
        Err(MailError::ReadOnly.into())
    }

    async fn send_message(&self, acct: &Account, out: Outgoing) -> anyhow::Result<ThreadMessage> {
        let mailer = self.mailer.as_ref().ok_or(MailError::Unsupported)?;

        // NOTE: the transport only; no IMAP session is opened, and nothing is
        // appended to Sent because Gmail files the relayed message itself.
        mailer.send(acct, &out).await?;
        Ok(sent_message(&out, dates::full(Some(now_secs()))))
    }

    fn capabilities(&self) -> Caps {
        // TODO: drafts in M5.
        Caps { flags: true, move_: true, send: self.mailer.is_some(), ..Caps::default() }
    }

    fn server_side_filters(&self) -> bool {
        true
    }
}

/// Seconds since the epoch, for the date of a message just sent.
fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
