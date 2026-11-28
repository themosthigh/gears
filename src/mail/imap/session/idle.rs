// DUMMY
//! A dedicated connection that waits for the server to announce changes
//! (IDLE, RFC 2177).
//!
//! WARN: never runs through the pool. An IDLE holds its connection for
//! minutes, which would starve every request behind the pool's one session.
//! Like the rest of `session/` it opens mailboxes read-only and sends nothing
//! that changes them.

use std::time::{Duration, Instant};

use async_imap::extensions::idle::IdleResponse;
use async_imap::imap_proto::{MailboxDatum, Response};

use super::{RawSession, from_imap, transport};
use crate::auth::Account;
use crate::mail::{Change, MailError};

/// One IDLE is ended and re-issued after this long: servers drop a quiet one
/// at 30 minutes (Gmail at about 29), and middleboxes much sooner.
pub const REIDLE_AFTER: Duration = Duration::from_secs(9 * 60);

/// A connection older than this is replaced, with a fresh access token: the
/// token it logged in with stops being valid after about an hour.
const MAX_AGE: Duration = Duration::from_secs(50 * 60);

/// Longest the start or the end of an IDLE may take before the connection is given up on.
const STEP_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug)]
pub enum IdleError {
    /// The server has no IDLE; only polling is left.
    Unsupported,
    Failed(MailError),
}

impl From<MailError> for IdleError {
    fn from(e: MailError) -> Self {
        Self::Failed(e)
    }
}

struct Conn {
    session: RawSession,
    born: Instant,
}

/// What the watcher of one mailbox of one account keeps between waits.
pub struct Idler {
    account: Account,
    mailbox: String,
    conn: Option<Conn>,
    /// `uid_next` when the last wait began; a larger one means mail came in
    /// between two IDLEs, when nothing was listening.
    seen_next: Option<u32>,
}

/// What an unsolicited answer received while idling means for the cache.
pub fn classify(resp: &Response<'_>) -> Change {
    match resp {
        Response::MailboxData(MailboxDatum::Exists(_) | MailboxDatum::Recent(_)) => Change::New,
        Response::Expunge(_) | Response::Vanished { .. } => Change::Expunge,
        Response::Fetch(..) => Change::Flags,
        // NOTE: anything else is not worth interpreting: the caller looks again.
        _ => Change::Timeout,
    }
}

/// Mail arrived while nobody was idling.
pub fn missed_mail(seen: Option<u32>, uid_next: u32) -> bool {
    seen.is_some_and(|s| uid_next > s)
}

impl Idler {
    pub fn new(account: Account, mailbox: String) -> Self {
        Self { account, mailbox, conn: None, seen_next: None }
    }

    /// Idles for at most `limit` (and never past [`REIDLE_AFTER`]) and
    /// reports what the server announced. A failure closes the connection;
    /// the next call opens a new one.
    pub async fn wait(&mut self, limit: Duration) -> Result<Change, IdleError> {
        let res = self.run(limit.min(REIDLE_AFTER)).await;
        if res.is_err() {
            self.seen_next = None;
        }
        res
    }

    async fn run(&mut self, limit: Duration) -> Result<Change, IdleError> {
        let mut conn = match self.conn.take().filter(|c| c.born.elapsed() < MAX_AGE) {
            Some(c) => c,
            None => self.open().await?,
        };

        // NOTE: re-opened every time (one cheap command), so mail that arrived
        // since the last wait shows in `uid_next` instead of being missed.
        let info = conn.session.examine(&self.mailbox).await.map_err(from_imap).map_err(IdleError::Failed)?;
        let next = info.uid_next.unwrap_or(0);
        let missed = missed_mail(self.seen_next, next);
        self.seen_next = Some(next);
        if missed {
            self.conn = Some(conn);
            return Ok(Change::New);
        }

        let Conn { session, born } = conn;
        let mut idle = session.idle();
        let step = |e| IdleError::Failed(from_imap(e));

        tokio::time::timeout(STEP_TIMEOUT, idle.init()).await.map_err(|_| timed_out())?.map_err(step)?;
        let change = {
            // NOTE: the stop handle must outlive the wait: dropping it interrupts it.
            let (waiting, _stop) = idle.wait_with_timeout(limit);
            match waiting.await.map_err(step)? {
                IdleResponse::NewData(data) => classify(data.parsed()),
                IdleResponse::Timeout | IdleResponse::ManualInterrupt => Change::Timeout,
            }
        };
        let session = tokio::time::timeout(STEP_TIMEOUT, idle.done()).await.map_err(|_| timed_out())?.map_err(step)?;

        self.conn = Some(Conn { session, born });
        Ok(change)
    }

    /// Connects (fetching a fresh token) and checks the server can IDLE.
    async fn open(&mut self) -> Result<Conn, IdleError> {
        let mut session = transport::connect(&self.account).await?;
        let caps = session.capabilities().await.map_err(from_imap)?;
        if !caps.has_str("IDLE") {
            return Err(IdleError::Unsupported);
        }
        // The new connection has seen nothing yet.
        self.seen_next = None;
        Ok(Conn { session, born: Instant::now() })
    }
}

fn timed_out() -> IdleError {
    IdleError::Failed(MailError::Network("the server took too long to answer".into()))
}

#[cfg(test)]
#[path = "idle_tests.rs"]
mod tests;
