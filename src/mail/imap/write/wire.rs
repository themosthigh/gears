//! What a write needs from a connection. The real one is `session.rs`;
//! tests use the recording fake in `fake_wire.rs`.

use async_trait::async_trait;

use crate::mail::MailError;

/// What SELECT told us about the mailbox.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Opened {
    pub uid_validity: Option<u32>,
}

/// Extensions the server advertises, as far as moving mail cares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Server {
    /// RFC 6851 atomic move.
    pub move_: bool,
    /// RFC 4315: needed to expunge only our UIDs.
    pub uidplus: bool,
}

/// The useful parts of the untagged answers to one command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reply {
    /// (old UID, new UID) pairs of a COPYUID response code.
    pub copyuid: Vec<(u32, u32)>,
    /// UIDs a SEARCH found.
    pub found: Vec<u32>,
    /// (UID, Gmail message id) pairs of a FETCH.
    pub msgids: Vec<(u32, u64)>,
}

#[async_trait]
pub trait Wire: Send {
    /// Opens `mailbox` read-write (STORE needs it).
    async fn select(&mut self, mailbox: &str) -> Result<Opened, MailError>;

    /// Sends the flag commands in one pipelined round trip; every one must be OK.
    async fn uid_store(&mut self, commands: &[String]) -> Result<(), MailError>;

    async fn server(&mut self) -> Result<Server, MailError>;

    /// Sends ONE command and waits for its answer. Commands are sequential on
    /// purpose: a later step must never run when an earlier one failed.
    async fn exec(&mut self, command: &str) -> Result<Reply, MailError>;
}
