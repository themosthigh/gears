// DUMMY
//! The fake server as a `MailSource`, so decorator tests have a wrapped source.

use crate::ui::icons;
use async_trait::async_trait;

use super::fake_remote::{ALL, FakeRemote, INBOX};
use crate::auth::Account;
use crate::mail::{
    BulkAction, Filter, Folder, MailError, MailQuery, MailSource, Message, MessageSummary, Page, PageRequest, RemoteRow,
    ThreadMessage, list_parts, message_id,
};

fn summary(mailbox: &str, r: &RemoteRow) -> MessageSummary {
    let (day, time) = list_parts(r.internal);
    MessageSummary {
        id: message_id(mailbox, r.uid),
        from: r.from_name.clone(),
        from_addr: r.from_addr.clone(),
        subject: r.subject.clone(),
        day,
        time,
        snippet: r.snippet.clone(),
        starred: r.starred,
        unread: r.unread,
        thread_count: 1,
        participants: r.from_name.split_whitespace().next().unwrap_or("").to_string(),
    }
}

/// The reader's message for a row: a body made of its snippet, so the same
/// row always renders the same message (a saved copy equals a fresh one).
pub(super) fn message_of(mailbox: &str, row: &RemoteRow) -> Message {
    let me = summary(mailbox, row);
    let body = format!("{} {}", row.snippet, row.subject);
    let turn = ThreadMessage {
        id: me.id.clone(),
        from: row.from_name.clone(),
        from_addr: row.from_addr.clone(),
        to: row.from_addr.clone(),
        date: me.time.clone(),
        body: body.clone(),
        is_me: false,
        ..Default::default()
    };
    Message { summary: me, to: row.from_addr.clone(), body, thread: vec![turn] }
}

fn folder(id: &str, name: &str) -> Folder {
    Folder { id: id.into(), name: name.into(), icon: icons::folder::LABEL, unread: 0 }
}

impl FakeRemote {
    /// Lets `apply` change flags on the fake server (it is read-only otherwise).
    pub fn allow_writes(&self) {
        self.with(|i| i.writable = true);
    }
}

#[async_trait]
impl MailSource for FakeRemote {
    async fn folders(&self, _: &Account) -> anyhow::Result<Vec<Folder>> {
        self.online()?;
        Ok(vec![folder("all", "All Mail"), folder("inbox", "Inbox"), folder("today", "Today"), folder("starred", "Starred")])
    }

    async fn unread_counts(&self, acct: &Account) -> anyhow::Result<std::collections::HashMap<String, u32>> {
        self.online()?;
        let mut out = std::collections::HashMap::new();
        out.insert("inbox".to_string(), crate::mail::MailboxSync::unseen(self, acct, INBOX).await?);
        Ok(out)
    }

    async fn messages(&self, _: &Account, view: &str, page: PageRequest, query: MailQuery) -> anyhow::Result<Page<MessageSummary>> {
        self.online()?;
        let mailbox = if view == "inbox" { INBOX } else { ALL };
        let cursor: Option<u32> = page.cursor.as_deref().and_then(|c| c.parse().ok());

        let rows: Vec<RemoteRow> = self.with(|i| {
            i.counters.messages += 1;
            i.log.push("messages");
            i.boxes_rows(mailbox)
        });
        let matches = |r: &&RemoteRow| {
            cursor.is_none_or(|c| r.uid < c)
                && match query.filter {
                    Filter::All => true,
                    Filter::Read => !r.unread,
                    Filter::Unread => r.unread,
                    Filter::Starred => r.starred,
                }
                && (query.text.is_empty() || r.subject.to_lowercase().contains(&query.text.to_lowercase()))
        };
        let hits: Vec<&RemoteRow> = rows.iter().rev().filter(matches).collect();

        let items: Vec<MessageSummary> = hits.iter().take(page.limit).map(|r| summary(mailbox, r)).collect();
        let next = (hits.len() > page.limit).then(|| items.last().and_then(|m| crate::mail::split_id(&m.id)).map(|(_, u)| u.to_string())).flatten();
        Ok(Page { items, next })
    }

    async fn apply(&self, _: &Account, ids: &[String], action: &BulkAction) -> anyhow::Result<()> {
        if !self.with(|i| i.writable) {
            return Err(MailError::ReadOnly.into());
        }
        self.online()?;
        let (flag, add) = super::write_through::target(action).ok_or(MailError::Unsupported)?;

        // The server side of a flag change, so tests can compare it with the cache.
        for (mailbox, uid) in ids.iter().filter_map(|id| crate::mail::split_id(id)) {
            let Some(row) = self.row(mailbox, uid) else { return Err(MailError::NotFound.into()) };
            let (unread, starred) = match flag {
                super::repo_rows::Flag::Unread => (add, row.starred),
                super::repo_rows::Flag::Starred => (row.unread, add),
            };
            self.set_flags(mailbox, uid, unread, starred);
        }
        Ok(())
    }

    async fn send(&self, _: &Account, _: &str, _: &str) -> anyhow::Result<ThreadMessage> {
        Err(MailError::ReadOnly.into())
    }

    async fn message(&self, _: &Account, id: &str) -> anyhow::Result<Message> {
        self.online()?;
        let (mailbox, uid) = crate::mail::split_id(id).ok_or(MailError::NotFound)?;
        let row = self.row(mailbox, uid).ok_or(MailError::NotFound)?;
        self.with(|i| i.counters.read_message += 1);
        Ok(message_of(mailbox, &row))
    }

    fn capabilities(&self) -> crate::mail::Caps {
        crate::mail::Caps { flags: self.with(|i| i.writable), ..Default::default() }
    }

    fn server_side_filters(&self) -> bool {
        true
    }
}
