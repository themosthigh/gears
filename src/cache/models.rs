// DUMMY
//! The tables of the local cache, one database file per account.
//!
//! NOTE: table names are explicit because the repo layer writes raw SQL for
//! the hot paths (bulk upserts, flag diffs) and must not depend on how the
//! ORM would pluralise a struct name.
//! NOTE: Gmail `X-GM-THRID` / `X-GM-MSGID` are u64 but SQLite integers are
//! i64 and the ORM rejects values above `i64::MAX`, so they are stored as the
//! bit-cast i64 (see `convert::to_db_id`).

/// Format version, owning account and creation time.
#[derive(Clone, Debug, toasty::Model)]
#[table = "meta"]
pub struct Meta {
    #[key]
    pub key: String,
    pub value: String,
}

/// A sidebar entry. `id` is the UI id ("inbox", "mb:Foo"), `mailbox` the raw
/// modified UTF-7 name that EXAMINE wants.
#[derive(Clone, Debug, toasty::Model)]
#[table = "folders"]
pub struct FolderRow {
    #[key]
    pub id: String,
    pub name: String,
    pub icon: String,
    pub mailbox: String,
    pub position: i64,
    pub unread: u32,
}

/// What is known about one mailbox of the server.
///
/// Window invariant: every server UID in `[floor_uid, uid_next)` has a row.
#[derive(Clone, Debug, toasty::Model)]
#[table = "mailbox_states"]
pub struct MailboxState {
    #[key]
    pub mailbox: String,
    pub uid_validity: u32,
    pub uid_next: u32,
    pub highest_modseq: Option<i64>,
    pub exists_count: u32,
    pub floor_uid: u32,
    /// The window reaches the oldest message of the mailbox.
    pub complete: bool,
    pub unseen: Option<u32>,
    pub synced_at: i64,
    pub reconciled_at: i64,
    pub touched_at: i64,
}

/// A message summary. No body is stored here.
#[derive(Clone, Debug, toasty::Model)]
#[table = "messages"]
// NOTE: the ORM expands each `#[index]` to a differently named index; clippy only sees equal arguments.
#[allow(clippy::duplicated_attributes)]
#[key(mailbox, uid)]
#[index(mailbox, unread, uid)]
#[index(mailbox, starred, uid)]
pub struct MessageRow {
    pub mailbox: String,
    pub uid: u32,
    #[index]
    pub thrid: Option<i64>,
    pub msgid: Option<i64>,
    pub internal_ts: Option<i64>,
    pub sender_name: String,
    pub sender_addr: String,
    pub subject: String,
    pub snippet: String,
    pub unread: bool,
    pub starred: bool,
}

/// Conversation data shared by the rows of one Gmail thread.
#[derive(Clone, Debug, toasty::Model)]
#[table = "threads"]
pub struct ThreadRow {
    #[key]
    pub thrid: i64,
    pub count: u32,
    pub participants: String,
    pub updated_at: i64,
    /// `count` is the thread's real size (from the membership index). Without
    /// it, `count` and `participants` cover only the messages cached.
    pub exact: bool,
}

/// A message the reader opened: the rendered `Message` as JSON text.
#[derive(Clone, Debug, toasty::Model)]
#[table = "opened"]
#[key(mailbox, uid)]
pub struct OpenedMessage {
    pub mailbox: String,
    pub uid: u32,
    pub thrid: Option<i64>,
    pub payload: String,
    pub size: i64,
    pub fetched_at: i64,
    #[index]
    pub last_access: i64,
}

pub use super::models_index::{MemberIndex, MemberRow};
