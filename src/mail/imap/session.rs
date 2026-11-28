// DUMMY
//! The only door to the server. Its own methods only look: LIST, EXAMINE,
//! STATUS, UID SEARCH, UID FETCH (PEEK only), the pipelined thread searches
//! and LOGOUT. The wrapped async-imap session is private; the one exception
//! is [`ReadOnlySession::raw_mut`], used by `write/` to SELECT and STORE.
//! `mail/write_isolation_tests.rs` fails if a mutating command shows up
//! anywhere in the mail sources outside `imap/write/`.

use std::collections::HashMap;

use async_imap::imap_proto::NameAttribute;
use futures::StreamExt;

use super::errors::from_imap;
use super::raw::{self, RawFetch};
use super::transport::{self, RawSession};
use crate::auth::Account;
use crate::mail::MailError;

mod idle;
mod items;
mod probe;

pub use idle::{IdleError, Idler, REIDLE_AFTER};

/// RFC 6154 special-use of a mailbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Special {
    None,
    All,
    Archive,
    Drafts,
    Flagged,
    Junk,
    Sent,
    Trash,
    Important,
}

/// One row of a LIST answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListEntry {
    /// Raw mailbox name (modified UTF-7), as the server wants it back.
    pub name: String,
    pub special: Special,
    pub selectable: bool,
}

pub use items::{FetchItems, fetch_command, is_peek_only, range_command};

fn special_of(attrs: &[NameAttribute<'_>]) -> Special {
    for a in attrs {
        match a {
            NameAttribute::All => return Special::All,
            NameAttribute::Archive => return Special::Archive,
            NameAttribute::Drafts => return Special::Drafts,
            NameAttribute::Flagged => return Special::Flagged,
            NameAttribute::Junk => return Special::Junk,
            NameAttribute::Sent => return Special::Sent,
            NameAttribute::Trash => return Special::Trash,
            NameAttribute::Extension(x) if x.trim_start_matches('\\').eq_ignore_ascii_case("Important") => {
                return Special::Important;
            }
            _ => {}
        }
    }
    Special::None
}

pub struct ReadOnlySession {
    inner: RawSession,
    /// Mailbox currently opened with EXAMINE.
    examined: Option<String>,
}

impl ReadOnlySession {
    pub async fn open(account: &Account) -> Result<Self, MailError> {
        Ok(Self { inner: transport::connect(account).await?, examined: None })
    }

    pub async fn list(&mut self) -> Result<Vec<ListEntry>, MailError> {
        let names = self.inner.list(Some(""), Some("*")).await.map_err(from_imap)?.collect::<Vec<_>>().await;
        let mut out = Vec::new();

        for n in names {
            let n = n.map_err(from_imap)?;
            let selectable = !n.attributes().iter().any(|a| matches!(a, NameAttribute::NoSelect));
            out.push(ListEntry { name: n.name().to_string(), special: special_of(n.attributes()), selectable });
        }
        Ok(out)
    }

    /// Opens `mailbox` read-only; `fresh` re-examines it even when open.
    pub async fn examine(&mut self, mailbox: &str, fresh: bool) -> Result<(), MailError> {
        if !fresh && self.examined.as_deref() == Some(mailbox) {
            return Ok(());
        }
        self.examined = None;
        self.inner.examine(mailbox).await.map_err(from_imap)?;
        self.examined = Some(mailbox.to_string());
        Ok(())
    }

    pub async fn unseen(&mut self, mailbox: &str) -> Result<u32, MailError> {
        let m = self.inner.status(mailbox, "(UNSEEN)").await.map_err(from_imap)?;
        Ok(m.unseen.unwrap_or(0))
    }

    /// UIDs matching `criteria` in the examined mailbox, newest first.
    pub async fn uid_search(&mut self, criteria: &str) -> Result<Vec<u32>, MailError> {
        // WARN: a line break would end the command and start another one.
        if criteria.contains(['\r', '\n']) {
            return Err(MailError::Protocol("invalid search".into()));
        }
        let mut ids: Vec<u32> = self.inner.uid_search(criteria).await.map_err(from_imap)?.into_iter().collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        Ok(ids)
    }

    /// Fetches `uids` of the examined mailbox, in the order the server answers.
    pub async fn uid_fetch(&mut self, uids: &[u32], items: FetchItems) -> Result<Vec<RawFetch>, MailError> {
        if uids.is_empty() {
            return Ok(vec![]);
        }
        debug_assert!(is_peek_only(items.items()));
        let answers = raw::run_all(&mut self.inner, &[fetch_command(uids, items)]).await?;

        let fetched = answers.into_iter().flatten().filter_map(|i| match i {
            raw::Item::Fetch(f) => Some(f),
            raw::Item::Search(_) | raw::Item::CopyUid(_) => None,
        });
        Ok(fetched.collect())
    }

    /// UIDs of every message of each Gmail thread, in the examined mailbox
    /// (use All Mail). All searches travel in one round trip.
    pub async fn thread_members(&mut self, thrids: &[u64]) -> Result<HashMap<u64, Vec<u32>>, MailError> {
        let cmds: Vec<String> = thrids.iter().map(|t| format!("UID SEARCH X-GM-THRID {t}")).collect();
        let answers = raw::run_all(&mut self.inner, &cmds).await?;

        let mut out = HashMap::new();
        for (t, a) in thrids.iter().zip(answers) {
            let mut ids: Vec<u32> = a
                .into_iter()
                .filter_map(|i| match i {
                    raw::Item::Search(ids) => Some(ids),
                    _ => None,
                })
                .flatten()
                .collect();
            ids.sort_unstable();
            out.insert(*t, ids);
        }
        Ok(out)
    }

    /// The connection itself, for the write module only (see `imap/write/`).
    pub(super) fn raw_mut(&mut self) -> &mut RawSession {
        &mut self.inner
    }

    /// Drops what is known about the opened mailbox, after something else
    /// (a SELECT) changed it behind this wrapper's back.
    pub(super) fn forget_examined(&mut self) {
        self.examined = None;
    }

    pub async fn logout(mut self) {
        // Best effort: the connection is dropped either way.
        let _ = self.inner.logout().await;
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
