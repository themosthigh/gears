// DUMMY
//! The fake server as a `MailboxSync` (the quirks of IMAP included).

use std::time::Duration;

use async_trait::async_trait;

use super::fake_remote::{ALL, FakeRemote, INBOX};
use crate::auth::Account;
use crate::mail::{Change, FlagSets, MailError, MailboxSync, Member, Message, RemoteBox, RemoteRow};

#[async_trait]
impl MailboxSync for FakeRemote {
    async fn mailboxes(&self, _: &Account) -> Result<Vec<(String, String)>, MailError> {
        self.reach("mailboxes").await?;
        Ok(vec![("all".into(), ALL.into()), ("inbox".into(), INBOX.into())])
    }

    async fn examine(&self, _: &Account, mailbox: &str) -> Result<RemoteBox, MailError> {
        self.reach("examine").await?;
        self.charge(1, 0, 0, 0);
        tokio::time::sleep(self.delay).await;
        self.with(|i| {
            i.log.push("examine");
            i.counters.examine += 1;
            let b = i.boxes.get(mailbox).ok_or(MailError::NotFound)?;
            Ok(RemoteBox { uid_validity: b.validity, uid_next: b.next, exists: b.rows.len() as u32, highest_modseq: None })
        })
    }

    async fn uids_since(&self, _: &Account, mailbox: &str, from: u32) -> Result<Vec<u32>, MailError> {
        self.reach("uids_since").await?;
        self.with(|i| i.counters.uids_since += 1);
        self.charge(1, 0, 0, 0);
        let all = self.uids(mailbox);
        let mut found: Vec<u32> = all.iter().copied().filter(|u| *u >= from).collect();
        // NOTE: `UID n:*` always includes the last UID, even when n is past the end.
        if found.is_empty() {
            found.extend(all.first());
        }
        Ok(found)
    }

    async fn all_uids(&self, _: &Account, mailbox: &str) -> Result<Vec<u32>, MailError> {
        self.reach("all_uids").await?;
        self.with(|i| i.counters.all_uids += 1);
        let all = self.uids(mailbox);
        self.charge(1, 1, 0, all.len() * 7);
        Ok(all)
    }

    async fn flag_sets(&self, _: &Account, mailbox: &str, from: u32) -> Result<FlagSets, MailError> {
        self.reach("flag_sets").await?;
        self.with(|i| i.counters.flag_sets += 1);
        self.charge(2, 0, 0, 0);
        let mut sets = FlagSets::default();
        for u in self.uids(mailbox).into_iter().filter(|u| *u >= from) {
            let r = self.row(mailbox, u).expect("listed");
            if r.unread {
                sets.unseen.push(u);
            }
            if r.starred {
                sets.flagged.push(u);
            }
        }
        Ok(sets)
    }

    async fn fetch_rows(&self, _: &Account, mailbox: &str, uids: &[u32], with_snippets: bool) -> Result<Vec<RemoteRow>, MailError> {
        self.reach("fetch_rows").await?;
        self.with(|i| {
            i.counters.fetch_rows += 1;
            if let Some(left) = i.fetches_left.as_mut() {
                if *left == 0 {
                    return Err(MailError::Network("connection dropped".into()));
                }
                *left -= 1;
            }
            let b = i.boxes.get(mailbox).ok_or(MailError::NotFound)?;
            let mut rows: Vec<RemoteRow> = uids.iter().filter_map(|u| b.rows.get(u).cloned()).collect();
            if !with_snippets {
                rows.iter_mut().for_each(|r| r.snippet.clear());
            }
            i.counters.rows_sent += rows.len();
            let l = i.latency;
            i.cost.charge(l, 1, 0, rows.len(), rows.len() * if with_snippets { super::fake_cost::SUMMARY_BYTES } else { super::fake_cost::LITE_BYTES });
            Ok(rows)
        })
    }

    async fn fetch_snippets(&self, _: &Account, mailbox: &str, uids: &[u32]) -> Result<Vec<(u32, String)>, MailError> {
        self.reach("fetch_snippets").await?;
        self.with(|i| {
            i.counters.fetch_snippets += 1;
            let b = i.boxes.get(mailbox).ok_or(MailError::NotFound)?;
            let found: Vec<(u32, String)> = uids.iter().filter_map(|u| b.rows.get(u).map(|r| (*u, r.snippet.clone()))).collect();
            let l = i.latency;
            i.cost.charge(l, 1, 0, found.len(), found.len() * 400);
            Ok(found)
        })
    }

    async fn members(&self, _: &Account, mailbox: &str, lo: u32, hi: u32) -> Result<Vec<Member>, MailError> {
        self.reach("members").await?;
        self.with(|i| {
            i.counters.members += 1;
            let b = i.boxes.get(mailbox).ok_or(MailError::NotFound)?;
            let found: Vec<Member> = b.rows.range(lo..=hi).map(|(u, r)| Member { uid: *u, thrid: r.thrid }).collect();
            // An index entry is cheap: no message is read, so no per-row latency.
            let l = i.latency;
            i.cost.charge(l, 1, 0, 0, found.len() * super::fake_cost::INDEX_BYTES);
            i.cost.rows += found.len();
            Ok(found)
        })
    }

    async fn unseen(&self, _: &Account, mailbox: &str) -> Result<u32, MailError> {
        self.reach("unseen").await?;
        self.charge(1, 0, 0, 0);
        Ok(self.with(|i| i.boxes.get(mailbox).map_or(0, |b| b.rows.values().filter(|r| r.unread).count() as u32)))
    }

    async fn fetch_message(&self, _: &Account, id: &str) -> Result<Message, MailError> {
        self.reach("fetch_message").await?;
        self.charge(1, 0, 0, 0);
        let (mailbox, uid) = crate::mail::split_id(id).ok_or(MailError::NotFound)?;
        self.with(|i| {
            i.log.push("fetch_message");
            i.counters.fetch_message += 1;
            if let Some(left) = i.messages_left.as_mut() {
                if *left == 0 {
                    return Err(MailError::Network("connection dropped".into()));
                }
                *left -= 1;
            }
            Ok(())
        })?;
        let row = self.row(mailbox, uid).ok_or(MailError::NotFound)?;
        Ok(super::fake_source::message_of(mailbox, &row))
    }

    async fn wait_for_change(&self, _: &Account, _: &str, timeout: Duration) -> Result<Change, MailError> {
        self.reach("wait_for_change").await?;
        match tokio::time::timeout(timeout, self.notify.notified()).await {
            Ok(()) => Ok(Change::New),
            Err(_) => Ok(Change::Timeout),
        }
    }
}
