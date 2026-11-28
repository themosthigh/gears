// DUMMY
//! The seam between the UI and wherever mail comes from.

use async_trait::async_trait;

use super::{BulkAction, Folder, Message, MessageSummary, Page, PageRequest, ThreadMessage};
use crate::auth::Account;

/// View ids understood by every source, besides real folder ids.
pub const SMART_VIEWS: [&str; 4] = ["all", "inbox", "today", "starred"];

// TODO: an IMAP implementation (see `imap.rs`) plugs in here, using
// `auth::access_token` for XOAUTH2. The UI only depends on this trait.
#[async_trait]
pub trait MailSource: Send + Sync {
    /// Smart views first (see [`SMART_VIEWS`]), then the account's folders.
    async fn folders(&self, acct: &Account) -> anyhow::Result<Vec<Folder>>;

    /// One page, newest first. `folder` is a smart view id or a folder id.
    // TODO: the IMAP source maps the cursor to a UID / sequence range.
    async fn messages(
        &self,
        acct: &Account,
        folder: &str,
        page: PageRequest,
    ) -> anyhow::Result<Page<MessageSummary>>;

    /// Applies `action` to every message in `ids`.
    async fn apply(&self, acct: &Account, ids: &[String], action: &BulkAction) -> anyhow::Result<()>;

    /// Replies in the thread of `message_id`; returns the stored message.
    // TODO: SMTP submission plus an IMAP APPEND to Sent.
    async fn send(&self, acct: &Account, message_id: &str, body: &str) -> anyhow::Result<ThreadMessage>;

    async fn message(&self, acct: &Account, id: &str) -> anyhow::Result<Message>;
}
