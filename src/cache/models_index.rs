// DUMMY
//! The membership index: which Gmail conversation every message of All Mail
//! belongs to, so thread sizes need no per-thread search.

/// One message of the indexed mailbox. About 20 bytes a row: 35,000 messages
/// are under a megabyte of file.
#[derive(Clone, Debug, toasty::Model)]
#[table = "members"]
#[key(mailbox, uid)]
pub struct MemberRow {
    pub mailbox: String,
    pub uid: u32,
    /// Bit-cast like `MessageRow::thrid`.
    #[index]
    pub thrid: i64,
}

/// How much of a mailbox the index covers: every UID in `[floor, next)`.
/// Complete (thread sizes are exact) once `floor` is 1.
#[derive(Clone, Debug, toasty::Model)]
#[table = "member_index"]
pub struct MemberIndex {
    #[key]
    pub mailbox: String,
    /// UIDs mean nothing under another validity: the index restarts.
    pub uid_validity: u32,
    pub floor: u32,
    pub next: u32,
    /// Last time the index was compared with the server's whole UID list.
    pub reconciled_at: i64,
}
