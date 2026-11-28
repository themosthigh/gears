// DUMMY
//! What the local cache needs to know about a mail server to stay in step
//! with it. The cache sees the server only through this trait; the IMAP
//! implementation lives in `imap/sync_ops.rs`.
//!
//! Every operation only observes: nothing here changes the mailbox.

use std::time::Duration;

use async_trait::async_trait;

use crate::auth::Account;
use crate::mail::{MailError, Message};

/// The numbers a mailbox reports when it is opened read-only (RFC 3501 s2.3.1.1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RemoteBox {
    /// UIDs are only comparable within one validity; a change voids every cached UID.
    pub uid_validity: u32,
    /// The UID the next arriving message gets; UIDs are never reused below it.
    pub uid_next: u32,
    /// Messages in the mailbox right now.
    pub exists: u32,
    /// Only present when the server speaks CONDSTORE; never relied upon.
    pub highest_modseq: Option<u64>,
}

/// One message as listed: what the cache keeps of a summary.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RemoteRow {
    pub uid: u32,
    /// Gmail conversation id.
    pub thrid: Option<u64>,
    /// Gmail message id.
    pub msgid: Option<u64>,
    /// INTERNALDATE as unix seconds.
    pub internal: Option<i64>,
    pub from_name: String,
    pub from_addr: String,
    pub subject: String,
    pub snippet: String,
    /// No `\Seen` flag.
    pub unread: bool,
    /// Has the `\Flagged` flag.
    pub starred: bool,
}

/// UIDs of a window that currently carry each flag.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FlagSets {
    pub unseen: Vec<u32>,
    pub flagged: Vec<u32>,
}

/// One message of the membership index: which Gmail conversation a UID of
/// All Mail belongs to. Counting these per `thrid` gives a thread's size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Member {
    pub uid: u32,
    pub thrid: Option<u64>,
}

/// What ended a [`MailboxSync::wait_for_change`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Mail arrived.
    New,
    /// Mail left the mailbox.
    Expunge,
    /// Flags of existing mail changed.
    Flags,
    /// Nothing is known to have happened; look anyway.
    Timeout,
}

/// How often a source without push notifications is asked to look again.
pub const POLL_INTERVAL: Duration = Duration::from_secs(90);

#[async_trait]
pub trait MailboxSync: Send + Sync {
    /// Sidebar id and raw (modified UTF-7) mailbox name of every view that is
    /// a whole mailbox: "all", "inbox" and the folders.
    async fn mailboxes(&self, acct: &Account) -> Result<Vec<(String, String)>, MailError>;

    /// Opens `mailbox` read-only, fresh, and reports its numbers.
    async fn examine(&self, acct: &Account, mailbox: &str) -> Result<RemoteBox, MailError>;

    /// UIDs from `from` upwards, newest first.
    // WARN: the server answers `UID n:*` with the last UID even when n is past
    // the end; implementations drop it and callers filter again.
    async fn uids_since(&self, acct: &Account, mailbox: &str, from: u32) -> Result<Vec<u32>, MailError>;

    /// Every UID of the mailbox, newest first.
    async fn all_uids(&self, acct: &Account, mailbox: &str) -> Result<Vec<u32>, MailError>;

    /// Unread and starred UIDs at or above `from`.
    async fn flag_sets(&self, acct: &Account, mailbox: &str, from: u32) -> Result<FlagSets, MailError>;

    /// The summaries of `uids`, in any order. Unknown UIDs are left out. The
    /// snippet (a read of the start of each body) is left empty unless asked for.
    async fn fetch_rows(&self, acct: &Account, mailbox: &str, uids: &[u32], with_snippets: bool) -> Result<Vec<RemoteRow>, MailError>;

    /// Only the snippets of `uids`, for rows listed without one.
    async fn fetch_snippets(&self, acct: &Account, mailbox: &str, uids: &[u32]) -> Result<Vec<(u32, String)>, MailError>;

    /// UID and Gmail thread of every message with a UID in `lo..=hi`, in one
    /// command (the holes of the range are fine). Only the range is asked for,
    /// so the answer stays small whatever the mailbox size.
    async fn members(&self, acct: &Account, mailbox: &str, lo: u32, hi: u32) -> Result<Vec<Member>, MailError>;

    /// Unread messages in the whole mailbox.
    async fn unseen(&self, acct: &Account, mailbox: &str) -> Result<u32, MailError>;

    /// The message `id` ("<mailbox>#<uid>") with its whole conversation, exactly
    /// as the reader gets it from `MailSource::message`. Used to save bodies
    /// ahead of the user opening them.
    async fn fetch_message(&self, acct: &Account, id: &str) -> Result<Message, MailError>;

    /// Returns when `mailbox` may have changed, or after at most `timeout`
    /// ([`Change::Timeout`]). The default is polling: it waits one
    /// [`POLL_INTERVAL`] (or `timeout` if shorter) and reports nothing known.
    // NOTE: sources with push (IMAP IDLE) override this and block until the
    // server speaks, so `timeout` is only the longest they may stay silent.
    async fn wait_for_change(&self, _acct: &Account, _mailbox: &str, timeout: Duration) -> Result<Change, MailError> {
        tokio::time::sleep(timeout.min(POLL_INTERVAL)).await;
        Ok(Change::Timeout)
    }
}
