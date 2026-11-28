// DUMMY
//! A `MailSource` backed by generated data, so the UI can be built without IMAP.

use crate::ui::icons;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use async_trait::async_trait;
use futures::stream::BoxStream;

use super::sample_gen::{Generated, generate_sample_messages};
use super::sample_live;
use super::sample_rich::sample_bytes;
use super::source::SMART_VIEWS;
use super::{
    BulkAction, Folder, MailQuery, Outgoing, MailSource, Message, MessageSummary, Page, PageRequest, ThreadMessage, calendar,
};
use crate::auth::Account;

/// Smart views, then real folders: (id, name, icon).
const VIEWS: [(&str, &str, &str); 9] = [
    ("all", "All Mail", icons::folder::ALL_MAIL),
    ("inbox", "Inbox", icons::folder::INBOX),
    ("today", "Today", icons::folder::TODAY),
    ("starred", "Starred", icons::folder::STARRED),
    ("sent", "Sent", icons::folder::SENT),
    ("drafts", "Drafts", icons::folder::DRAFTS),
    ("archive", "Archive", icons::folder::ARCHIVE),
    ("spam", "Spam", icons::folder::SPAM),
    ("trash", "Trash", icons::folder::TRASH),
];

/// Artificial latency of a page, so the loading state can be seen.
/// NOTE: zero in tests, which would otherwise sleep for no reason.
const PAGE_DELAY: Duration = if cfg!(test) { Duration::ZERO } else { Duration::from_millis(300) };

pub struct SampleSource;

/// Generated mail per account email; generating hundreds of threads on every
/// call would stall the UI.
fn mailbox(acct: &Account) -> Arc<Vec<Generated>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Vec<Generated>>>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().expect("sample cache poisoned");
    cache.entry(acct.email.clone()).or_insert_with(|| Arc::new(generate_sample_messages(acct))).clone()
}

/// Whether a generated message belongs to a smart view or folder. Trash and
/// Spam stay out of "All Mail", as in Gmail.
fn in_view(g: &Generated, view: &str) -> bool {
    let s = &g.message.summary;
    match view {
        "all" => !matches!(g.folder, "spam" | "trash"),
        "today" => s.day == calendar::heading(calendar::today()),
        "starred" => s.starred,
        id => g.folder == id,
    }
}

#[async_trait]
impl MailSource for SampleSource {
    async fn folders(&self, acct: &Account) -> anyhow::Result<Vec<Folder>> {
        debug_assert!(VIEWS.iter().zip(SMART_VIEWS).all(|(v, id)| v.0 == id));
        let (live, all) = (sample_live::overlay(acct), mailbox(acct));

        Ok(VIEWS
            .iter()
            .map(|&(id, name, icon)| Folder {
                id: id.into(),
                name: name.into(),
                icon,
                unread: live.iter().map(|g| &**g).chain(all.iter()).filter(|g| in_view(g, id) && g.message.summary.unread).count() as u32,
            })
            .collect())
    }

    // NOTE: `_query` is ignored; the sample source leaves filtering to the UI
    // (`server_side_filters` is false), which gives the same results.
    async fn messages(
        &self,
        acct: &Account,
        folder: &str,
        page: PageRequest,
        _query: MailQuery,
    ) -> anyhow::Result<Page<MessageSummary>> {
        tokio::time::sleep(PAGE_DELAY).await;

        // The cursor is the number of matching messages already delivered.
        let start: usize = match &page.cursor {
            Some(c) => c.parse().map_err(|_| anyhow::anyhow!("bad cursor: {c}"))?,
            None => 0,
        };
        // NOTE: mail delivered by the dev ticks goes in front of the stored mail.
        let (live, all) = (sample_live::overlay(acct), mailbox(acct));
        let mut matching = live.iter().map(|g| &**g).chain(all.iter()).filter(|g| in_view(g, folder)).skip(start);

        let items: Vec<MessageSummary> = matching.by_ref().take(page.limit).map(|g| g.message.summary.clone()).collect();
        let next = matching.next().map(|_| (start + items.len()).to_string());
        Ok(Page { items, next })
    }

    async fn message(&self, acct: &Account, id: &str) -> anyhow::Result<Message> {
        let (live, all) = (sample_live::overlay(acct), mailbox(acct));
        live.iter()
            .map(|g| &**g)
            .chain(all.iter())
            .map(|g| &g.message)
            .find(|m| m.summary.id == id)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("no such message: {id}"))
    }

    async fn watch(&self, acct: &Account, _folder: &str) -> Option<BoxStream<'static, ()>> {
        Some(sample_live::ticks(acct.clone(), sample_live::LIVE_PERIOD))
    }

    fn capabilities(&self) -> super::Caps {
        super::Caps::FULL
    }

    async fn apply(&self, _acct: &Account, _ids: &[String], _action: &BulkAction) -> anyhow::Result<()> {
        // NOTE: the sample mailbox is read-only; the UI keeps the change locally.
        Ok(())
    }

    async fn attachment(&self, acct: &Account, message_id: &str, attachment_id: &str) -> anyhow::Result<Vec<u8>> {
        let all = mailbox(acct);
        let part = all
            .iter()
            .flat_map(|g| &g.message.thread)
            .find(|t| t.id == message_id)
            .and_then(|t| t.attachments.iter().find(|a| a.id == attachment_id))
            .ok_or(super::MailError::NotFound)?;
        Ok(sample_bytes(part))
    }

    async fn send(&self, acct: &Account, message_id: &str, body: &str) -> anyhow::Result<ThreadMessage> {
        let body = body.trim();
        if body.is_empty() {
            anyhow::bail!("the message is empty");
        }
        let last = self.message(acct, message_id).await?.thread.pop().expect("threads are never empty");

        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let secs = now.as_secs();
        Ok(ThreadMessage {
            id: format!("{message_id}.sent-{}", now.as_millis()),
            from: "Me".into(),
            from_addr: acct.email.clone(),
            // Reply to the other side of the conversation.
            to: if last.is_me { last.to } else { last.from_addr },
            date: format!("{}, {:02}:{:02}", calendar::heading(calendar::today()), secs % 86_400 / 3600, secs % 3600 / 60),
            body: body.into(),
            is_me: true,
            ..Default::default()
        })
    }

    async fn send_message(&self, acct: &Account, out: Outgoing) -> anyhow::Result<ThreadMessage> {
        if out.body.trim().is_empty() {
            anyhow::bail!("the message is empty");
        }
        // NOTE: nothing leaves the process; the sample mailbox only shows the sent card.
        let _ = acct;
        Ok(super::sent_message(&out, calendar::now_label()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acct(email: &str) -> Account {
        Account { email: email.into(), name: None }
    }

    fn req(cursor: Option<String>) -> PageRequest {
        PageRequest { cursor, limit: 30, refresh: false }
    }

    #[tokio::test]
    async fn accounts_differ_but_are_stable() {
        let (a, b) = (acct("you@gmail.com"), acct("work@acme.corp"));

        let ma = SampleSource.messages(&a, "inbox", req(None), MailQuery::default()).await.unwrap();
        let mb = SampleSource.messages(&b, "inbox", req(None), MailQuery::default()).await.unwrap();
        assert!(!ma.items.is_empty());
        assert_ne!(ma.items[0].subject, mb.items[0].subject);
        assert_eq!(ma, SampleSource.messages(&a, "inbox", req(None), MailQuery::default()).await.unwrap());

        let starred = SampleSource.messages(&a, "starred", req(None), MailQuery::default()).await.unwrap();
        assert!(starred.items.iter().all(|m| m.starred));
        assert!(SampleSource.message(&a, "999999").await.is_err());
    }

    #[tokio::test]
    async fn cursor_walks_the_whole_folder_without_overlap() {
        let a = acct("you@gmail.com");
        let (mut ids, mut cursor) = (Vec::new(), None);

        loop {
            let page = SampleSource.messages(&a, "inbox", req(cursor), MailQuery::default()).await.unwrap();
            assert!(page.items.len() <= 30);
            ids.extend(page.items.into_iter().map(|m| m.id));
            cursor = page.next;
            if cursor.is_none() {
                break;
            }
        }
        let unique: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(ids.len(), 320);
        assert_eq!(unique.len(), ids.len());
    }

    #[tokio::test]
    async fn send_returns_a_message_from_me() {
        let a = acct("you@gmail.com");
        let m = SampleSource.send(&a, "0", "  hello  ").await.unwrap();
        assert!(m.is_me);
        assert_eq!(m.body, "hello");
        assert!(SampleSource.send(&a, "0", "  ").await.is_err());
    }
}
