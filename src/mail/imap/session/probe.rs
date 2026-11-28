// DUMMY
//! The read-only questions the local cache asks (see `crate::mail::MailboxSync`).
//!
//! Every command is a fixed template with numbers filled in; nothing here
//! takes text from a caller.

use super::{FetchItems, ReadOnlySession, is_peek_only, range_command, raw};
use super::super::raw::RawFetch;
use crate::mail::{FlagSets, MailError, RemoteBox};

impl ReadOnlySession {
    /// EXAMINE, always (no shortcut when the mailbox is already open), and
    /// the numbers the server reports for it.
    pub async fn examine_info(&mut self, mailbox: &str) -> Result<RemoteBox, MailError> {
        self.examined = None;
        let m = self.inner.examine(mailbox).await.map_err(super::from_imap)?;
        self.examined = Some(mailbox.to_string());

        Ok(RemoteBox {
            uid_validity: m.uid_validity.ok_or_else(|| MailError::Protocol("no UIDVALIDITY".into()))?,
            uid_next: m.uid_next.unwrap_or(1),
            exists: m.exists,
            highest_modseq: m.highest_modseq,
        })
    }

    /// UIDs from `from` upwards, newest first.
    // WARN: `UID n:*` answers with the last UID even when `n` is past the
    // end of the mailbox; those answers are dropped here.
    pub async fn uids_from(&mut self, from: u32) -> Result<Vec<u32>, MailError> {
        let found = self.uid_search(&format!("UID {from}:*")).await?;
        Ok(found.into_iter().filter(|u| *u >= from).collect())
    }

    /// Fetches the UIDs `lo..=hi` of the examined mailbox in one command.
    /// Holes in the range are fine; only existing messages answer.
    // WARN: the server may answer for UIDs outside a range written with `*`
    // (never here), so the answer is filtered anyway.
    pub async fn uid_fetch_range(&mut self, lo: u32, hi: u32, items: FetchItems) -> Result<Vec<RawFetch>, MailError> {
        if lo > hi {
            return Ok(vec![]);
        }
        debug_assert!(is_peek_only(items.items()));
        let answers = raw::run_all(&mut self.inner, &[range_command(lo, hi, items)]).await?;

        let fetched = answers.into_iter().flatten().filter_map(|i| match i {
            raw::Item::Fetch(f) if (lo..=hi).contains(&f.uid) => Some(f),
            _ => None,
        });
        Ok(fetched.collect())
    }

    /// Unread and starred UIDs from `from` upwards, in one round trip.
    pub async fn flag_sets(&mut self, from: u32) -> Result<FlagSets, MailError> {
        let cmds = [format!("UID SEARCH UID {from}:* UNSEEN"), format!("UID SEARCH UID {from}:* FLAGGED")];
        let mut answers = raw::run_all(&mut self.inner, &cmds).await?.into_iter();

        let mut take = || -> Vec<u32> {
            let mut ids: Vec<u32> = answers
                .next()
                .unwrap_or_default()
                .into_iter()
                .filter_map(|i| match i {
                    raw::Item::Search(ids) => Some(ids),
                    raw::Item::Fetch(_) => None,
                })
                .flatten()
                .filter(|u| *u >= from)
                .collect();
            ids.sort_unstable_by(|a, b| b.cmp(a));
            ids
        };
        let unseen = take();
        Ok(FlagSets { unseen, flagged: take() })
    }
}
