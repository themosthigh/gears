// DUMMY
//! The seam between the UI and wherever mail comes from.

use std::collections::HashMap;

use async_trait::async_trait;
use futures::stream::BoxStream;

use super::{Outgoing, ApplyReport, Validity, BulkAction, Folder, MailQuery, Message, MessageSummary, Page, PageRequest, ThreadMessage};
use crate::auth::Account;

/// View ids understood by every source, besides real folder ids.
pub const SMART_VIEWS: [&str; 4] = ["all", "inbox", "today", "starred"];

/// What a source can really change on the server. The UI gates each kind of
/// action on its own flag, so a source can grow write support step by step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// Read, unread, star and unstar persist.
    pub flags: bool,
    /// Archive, spam, trash, delete and move persist.
    pub move_: bool,
    /// Replies and new mail can be sent.
    pub send: bool,
    /// Drafts are saved and discarded on the server.
    pub drafts: bool,
}

impl Caps {
    /// A source that can do everything (the sample mailbox).
    pub const FULL: Caps = Caps { flags: true, move_: true, send: true, drafts: true };

    #[allow(dead_code)]
    pub fn any(self) -> bool {
        self.flags || self.move_ || self.send || self.drafts
    }
}

/// The UI only depends on this trait; see `ImapSource` and `SampleSource`.
#[async_trait]
pub trait MailSource: Send + Sync {
    /// Smart views first (see [`SMART_VIEWS`]), then the account's folders.
    /// Sources may leave `unread` at 0 and report it from [`Self::unread_counts`].
    async fn folders(&self, acct: &Account) -> anyhow::Result<Vec<Folder>>;

    /// Unread count per folder id. Split from `folders` so a slow source can
    /// show the sidebar first and fill the badges in later.
    async fn unread_counts(&self, acct: &Account) -> anyhow::Result<HashMap<String, u32>> {
        Ok(self.folders(acct).await?.into_iter().map(|f| (f.id, f.unread)).collect())
    }

    /// One page, newest first. `folder` is a smart view id or a folder id.
    /// `query` only matters when [`Self::server_side_filters`] is true.
    async fn messages(
        &self,
        acct: &Account,
        folder: &str,
        page: PageRequest,
        query: MailQuery,
    ) -> anyhow::Result<Page<MessageSummary>>;

    /// Applies `action` to every message in `ids`.
    async fn apply(&self, acct: &Account, ids: &[String], action: &BulkAction) -> anyhow::Result<()>;

    /// Like [`Self::apply`], but answers per id and takes the UIDVALIDITY the
    /// caller knows, so a renumbered mailbox is refused instead of written to.
    /// A source that cannot map ids keeps this default.
    async fn apply_report(&self, acct: &Account, ids: &[String], action: &BulkAction, _guard: &Validity) -> anyhow::Result<ApplyReport> {
        self.apply(acct, ids, action).await?;
        Ok(ApplyReport::all_done(ids))
    }

    /// Replies in the thread of `message_id`; returns the stored message.
    // NOTE: the reader uses `send_message` now; this stays for sources that
    // can only answer with a body, and keeps its `ReadOnly` answers alive.
    #[allow(dead_code)]
    async fn send(&self, acct: &Account, message_id: &str, body: &str) -> anyhow::Result<ThreadMessage>;

    /// Sends a composed message and returns how it appears in the thread.
    /// Additive next to [`Self::send`]; a source that cannot send keeps this
    /// default. Sources must not write the message anywhere else on success
    /// (Gmail files sent mail itself), and a failure leaves nothing behind.
    async fn send_message(&self, _acct: &Account, _out: Outgoing) -> anyhow::Result<ThreadMessage> {
        Err(super::MailError::Unsupported.into())
    }

    async fn message(&self, acct: &Account, id: &str) -> anyhow::Result<Message>;

    /// Decoded bytes of one attachment (or inline part), fetched on demand;
    /// `message_id` is a `ThreadMessage::id` and `attachment_id` an
    /// `Attachment::id`. Never marks the message as read.
    async fn attachment(&self, _acct: &Account, _message_id: &str, _attachment_id: &str) -> anyhow::Result<Vec<u8>> {
        Err(super::MailError::Unsupported.into())
    }

    /// What the source already has locally, answered instantly and possibly
    /// out of date (a cache). `None` when it has nothing, which is also the
    /// answer of sources without a cache. The authoritative methods above
    /// stay the source of truth: their answer replaces these.
    async fn cached_folders(&self, _acct: &Account) -> Option<Vec<Folder>> {
        None
    }

    async fn cached_unread_counts(&self, _acct: &Account) -> Option<HashMap<String, u32>> {
        None
    }

    /// The same request as [`Self::messages`], answered from local data only.
    async fn cached_messages(&self, _acct: &Account, _folder: &str, _page: PageRequest, _query: MailQuery) -> Option<Page<MessageSummary>> {
        None
    }

    async fn cached_message(&self, _acct: &Account, _id: &str) -> Option<Message> {
        None
    }

    /// What this source can write. Nothing by default: a source opts in.
    // NOTE: gate UI actions on this, not on `read_only`, which only says "nothing at all".
    fn capabilities(&self) -> Caps {
        Caps::default()
    }

    /// True when `apply` and `send` can never succeed. Derived from [`Self::capabilities`].
    // NOTE: the UI gates on capabilities now; this stays as the derived summary.
    #[allow(dead_code)]
    fn read_only(&self) -> bool {
        !self.capabilities().any()
    }

    /// True when the source narrows listings itself (filter and search over
    /// the whole mailbox); otherwise the UI filters the rows it has loaded.
    fn server_side_filters(&self) -> bool {
        false
    }

    /// Ticks whenever `folder` of `acct` may have new mail, for as long as the
    /// stream is held. `None` when the source cannot tell (the UI then relies
    /// on the refresh button). A tick only says "look again": the caller reads
    /// the rows through [`Self::cached_messages`] or [`Self::messages`].
    async fn watch(&self, _acct: &Account, _folder: &str) -> Option<BoxStream<'static, ()>> {
        None
    }
}
