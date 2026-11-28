// DUMMY
//! The operations the local cache syncs with, over the read-only session.
//!
//! WARN: observation only. Each operation re-opens its mailbox with EXAMINE
//! (another request may have changed the open one in between) and then only
//! searches and fetches with BODY.PEEK, through the fixed templates of `session`.

use std::time::Duration;

use async_trait::async_trait;
use futures::FutureExt;

use super::pool::Ctx;
use super::session::FetchItems;
use super::{ImapSource, reading, summary};
use crate::auth::Account;
use crate::mail::{Change, FlagSets, MailError, MailboxSync, Member, Message, RemoteBox, RemoteRow};

async fn mailboxes(mut c: Ctx<'_>) -> Result<Vec<(String, String)>, MailError> {
    let map = c.folder_map().await?;
    let mut out = vec![("all".to_string(), map.all_mail.clone()), ("inbox".to_string(), "INBOX".to_string())];
    out.extend(map.entries.iter().map(|e| (e.id.clone(), e.mailbox.clone())));
    Ok(out)
}

async fn rows(c: &mut Ctx<'_>, mailbox: &str, uids: &[u32], snippets: bool) -> Result<Vec<RemoteRow>, MailError> {
    c.session.examine(mailbox, false).await?;
    let items = if snippets { FetchItems::Summary } else { FetchItems::SummaryLite };
    let fetched = c.session.uid_fetch(uids, items).await?;

    Ok(fetched
        .iter()
        .map(|f| {
            let s = summary::summary(f, mailbox);
            RemoteRow {
                uid: f.uid,
                thrid: f.thrid,
                msgid: f.msgid,
                internal: f.internal,
                from_name: s.from,
                from_addr: s.from_addr,
                subject: s.subject,
                snippet: s.snippet,
                unread: !f.seen,
                starred: f.flagged,
            }
        })
        .collect())
}

/// UID and thread of every message in `lo..=hi`: one command, whatever the size.
async fn members(c: &mut Ctx<'_>, mailbox: &str, lo: u32, hi: u32) -> Result<Vec<Member>, MailError> {
    c.session.examine(mailbox, false).await?;
    let fetched = c.session.uid_fetch_range(lo, hi, FetchItems::Members).await?;
    Ok(fetched.into_iter().map(|f| Member { uid: f.uid, thrid: f.thrid }).collect())
}

/// Snippets of `uids`, read from the start of each body.
async fn snippets(c: &mut Ctx<'_>, mailbox: &str, uids: &[u32]) -> Result<Vec<(u32, String)>, MailError> {
    c.session.examine(mailbox, false).await?;
    let fetched = c.session.uid_fetch(uids, FetchItems::Snippet).await?;
    Ok(fetched.iter().map(|f| (f.uid, summary::snippet_of(f))).collect())
}

#[async_trait]
impl MailboxSync for ImapSource {
    async fn mailboxes(&self, acct: &Account) -> Result<Vec<(String, String)>, MailError> {
        self.pool.with(acct, |c| mailboxes(c).boxed()).await
    }

    async fn examine(&self, acct: &Account, mailbox: &str) -> Result<RemoteBox, MailError> {
        let mb = mailbox.to_string();
        self.pool.with(acct, |c| {
            let mb = mb.clone();
            async move { c.session.examine_info(&mb).await }.boxed()
        })
        .await
    }

    async fn uids_since(&self, acct: &Account, mailbox: &str, from: u32) -> Result<Vec<u32>, MailError> {
        let mb = mailbox.to_string();
        self.pool.with(acct, |c| {
            let mb = mb.clone();
            async move {
                c.session.examine(&mb, false).await?;
                c.session.uids_from(from).await
            }
            .boxed()
        })
        .await
    }

    async fn all_uids(&self, acct: &Account, mailbox: &str) -> Result<Vec<u32>, MailError> {
        let mb = mailbox.to_string();
        self.pool.with(acct, |c| {
            let mb = mb.clone();
            async move {
                c.session.examine(&mb, false).await?;
                c.session.uid_search("ALL").await
            }
            .boxed()
        })
        .await
    }

    async fn flag_sets(&self, acct: &Account, mailbox: &str, from: u32) -> Result<FlagSets, MailError> {
        let mb = mailbox.to_string();
        self.pool.with(acct, |c| {
            let mb = mb.clone();
            async move {
                c.session.examine(&mb, false).await?;
                c.session.flag_sets(from).await
            }
            .boxed()
        })
        .await
    }

    async fn fetch_rows(&self, acct: &Account, mailbox: &str, uids: &[u32], with_snippets: bool) -> Result<Vec<RemoteRow>, MailError> {
        let (mb, uids) = (mailbox.to_string(), uids.to_vec());
        self.pool.with(acct, |mut c| {
            let (mb, uids) = (mb.clone(), uids.clone());
            async move { rows(&mut c, &mb, &uids, with_snippets).await }.boxed()
        })
        .await
    }

    async fn fetch_snippets(&self, acct: &Account, mailbox: &str, uids: &[u32]) -> Result<Vec<(u32, String)>, MailError> {
        let (mb, uids) = (mailbox.to_string(), uids.to_vec());
        self.pool.with(acct, |mut c| {
            let (mb, uids) = (mb.clone(), uids.clone());
            async move { snippets(&mut c, &mb, &uids).await }.boxed()
        })
        .await
    }

    async fn members(&self, acct: &Account, mailbox: &str, lo: u32, hi: u32) -> Result<Vec<Member>, MailError> {
        let mb = mailbox.to_string();
        self.pool.with(acct, |mut c| {
            let mb = mb.clone();
            async move { members(&mut c, &mb, lo, hi).await }.boxed()
        })
        .await
    }

    async fn unseen(&self, acct: &Account, mailbox: &str) -> Result<u32, MailError> {
        let mb = mailbox.to_string();
        self.pool.with(acct, |c| {
            let mb = mb.clone();
            async move { c.session.unseen(&mb).await }.boxed()
        })
        .await
    }

    async fn fetch_message(&self, acct: &Account, id: &str) -> Result<Message, MailError> {
        // NOTE: the very code path of `MailSource::message` (BODY.PEEK only), one message per pool call.
        let (id, me) = (id.to_string(), acct.email.clone());
        self.pool.with(acct, |c| {
            let (id, me) = (id.clone(), me.clone());
            async move { reading::message(c, &id, &me).await }.boxed()
        })
        .await
    }

    async fn wait_for_change(&self, acct: &Account, mailbox: &str, timeout: Duration) -> Result<Change, MailError> {
        self.wait_for_change_impl(acct, mailbox, timeout).await
    }
}
