// DUMMY
//! Message pages: from the window, with a tail from the server past it.

use chrono::Local;

use super::CachedSource;
use crate::cache::lap::Lap;
use crate::auth::Account;
use crate::cache::convert::summary_of;
use crate::cache::models::{MailboxState, MessageRow};
use crate::cache::plan::{self, Scope};
use crate::cache::repo_rows::PageQuery;
use crate::cache::sync::Freshness;
use crate::cache::Store;
use crate::mail::{MailError, MailQuery, MessageSummary, Page, PageRequest};

/// Local midnight today as unix seconds, for the Today view.
fn midnight() -> i64 {
    let day = Local::now().date_naive();
    day.and_hms_opt(0, 0, 0).and_then(|t| t.and_local_timezone(Local).earliest()).map_or(0, |t| t.timestamp())
}

/// What follows the rows the window gave.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Next {
    End,
    /// More rows in the window, below this UID.
    Window(u32),
    /// The window ran out; the server continues below this UID.
    Server(u32),
}

pub(super) struct WindowRows {
    pub items: Vec<MessageSummary>,
    pub next: Next,
}

/// A page of the window. `cursor` is the last UID of the previous page.
async fn window_page(store: &Store, mailbox: &str, sc: &Scope, st: &MailboxState, cursor: Option<u32>, limit: usize) -> anyhow::Result<WindowRows> {
    let q = PageQuery { floor: st.floor_uid, before: cursor, unread: sc.unread, starred: sc.starred, since: sc.since, limit: limit + 1 };
    let mut rows = store.page(mailbox, &q).await?;

    let next = if rows.len() > limit {
        rows.truncate(limit);
        Next::Window(rows.last().map_or(0, |r| r.uid))
    } else if st.complete {
        Next::End
    } else {
        // Past the window the server answers; a cursor already below the floor stays as it is.
        Next::Server(cursor.filter(|c| *c < st.floor_uid).unwrap_or(st.floor_uid))
    };
    Ok(WindowRows { items: summaries(store, &rows).await?, next })
}

async fn summaries(store: &Store, rows: &[MessageRow]) -> anyhow::Result<Vec<MessageSummary>> {
    let thrids: Vec<i64> = rows.iter().filter_map(|r| r.thrid).collect();
    let threads = store.threads(&thrids).await?;
    Ok(rows.iter().map(|r| summary_of(r, r.thrid.and_then(|t| threads.get(&t)))).collect())
}

fn cursor_of(page: &PageRequest) -> Option<Option<u32>> {
    match &page.cursor {
        None => Some(None),
        Some(c) => c.parse().ok().map(Some),
    }
}

fn cursor_text(next: Next) -> Option<String> {
    match next {
        Next::End => None,
        Next::Window(u) | Next::Server(u) => Some(u.to_string()),
    }
}

impl CachedSource {
    /// The mailbox behind a view's base id, from what was saved (no network).
    async fn saved_mailbox(&self, store: &Store, base: &str) -> Option<String> {
        if let Some(raw) = base.strip_prefix("mb:") {
            return Some(raw.to_string());
        }
        // NOTE: INBOX is the one mailbox name IMAP fixes (RFC 3501 s5.1).
        let known = store.mailbox_of(base).await.ok().flatten().filter(|m| !m.is_empty());
        known.or_else(|| (base == "inbox").then(|| "INBOX".to_string()))
    }

    pub(super) async fn mailbox_for(&self, store: &Store, acct: &Account, base: &str) -> Option<String> {
        if let Some(m) = self.saved_mailbox(store, base).await {
            return Some(m);
        }
        let all = self.sync.mailboxes(acct).await.ok()?;
        all.into_iter().find(|(id, _)| id == base).map(|(_, m)| m)
    }

    /// The server's answer: sync the window, then page from it, and from the
    /// server below it. Any problem with the cache itself falls back to the
    /// wrapped source; a problem reaching the server is reported as it is.
    pub(super) async fn page_through(&self, acct: &Account, folder: &str, page: PageRequest, query: MailQuery) -> anyhow::Result<Page<MessageSummary>> {
        let Some(sc) = plan::scope(folder, &query, midnight()) else { return self.inner.messages(acct, folder, page, query).await };
        let Some(store) = self.store(acct).await else { return self.inner.messages(acct, folder, page, query).await };
        // Background work yields while this request runs.
        let _foreground = store.gate.enter();
        let (Some(cursor), Some(mailbox)) = (cursor_of(&page), self.mailbox_for(&store, acct, &sc.base).await) else {
            return self.inner.messages(acct, folder, page, query).await;
        };

        if cursor.is_none() {
            let fresh = if page.refresh { Freshness::Refresh } else { Freshness::Normal };
            let sync = self.refresh_first_page(&store, acct, &mailbox, fresh).await;
            match sync {
                Ok(()) => {}
                Err(e) if MailError::of(&e).is_some() => return Err(e),
                Err(e) => {
                    tracing::warn!(error = %e, "sync failed, using the server directly");
                    return self.inner.messages(acct, folder, page, query).await;
                }
            }
        }

        let local = match store.state(&mailbox).await {
            Ok(Some(st)) => window_page(&store, &mailbox, &sc, &st, cursor, page.limit).await,
            Ok(None) => return self.inner.messages(acct, folder, page, query).await,
            Err(e) => Err(e),
        };
        let Ok(WindowRows { mut items, next }) = local else {
            tracing::warn!("window query failed, using the server directly");
            return self.inner.messages(acct, folder, page, query).await;
        };

        let Next::Server(at) = next else { return Ok(Page { items, next: cursor_text(next) }) };
        if items.len() >= page.limit {
            return Ok(Page { items, next: Some(at.to_string()) });
        }

        // Below the window: ask the server for the rest of the page and keep it.
        let rest = PageRequest { cursor: Some(at.to_string()), limit: page.limit - items.len(), refresh: false };
        match self.inner.messages(acct, folder, rest, query).await {
            Ok(tail) => {
                self.remember_tail(&store, acct, &mailbox, &sc, at, &tail.items).await;
                items.extend(tail.items);
                Ok(Page { items, next: tail.next })
            }
            // Rows were found: show them, the footer retries the rest.
            Err(_) if !items.is_empty() => Ok(Page { items, next: Some(at.to_string()) }),
            Err(e) => Err(e),
        }
    }

    /// The same page from the cache alone, or `None` when it has nothing.
    pub(super) async fn saved_page(&self, acct: &Account, folder: &str, page: PageRequest, query: MailQuery) -> Option<Page<MessageSummary>> {
        let mut lap = Lap::new("saved page");
        let store = self.store(acct).await?;
        lap.stage("store", 1);
        let cursor = cursor_of(&page)?;
        let free = MailQuery { text: String::new(), ..query.clone() };
        let sc = plan::scope(folder, &free, midnight())?;
        let mailbox = self.saved_mailbox(&store, &sc.base).await?;
        let st = store.state(&mailbox).await.ok().flatten()?;
        lap.stage("state", 1);

        if query.text.trim().is_empty() {
            let local = match window_page(&store, &mailbox, &sc, &st, cursor, page.limit).await {
                Ok(l) => l,
                Err(e) => {
                    // WARN: a stale schema once failed here silently and left the list empty.
                    tracing::warn!(target: "gears::cache", error = %e, "saved page unreadable");
                    return None;
                }
            };
            lap.stage("window", local.items.len());
            return Some(Page { items: local.items, next: cursor_text(local.next) });
        }

        // Free text: a plain substring match over the window, until the server answers.
        let mut rows = store.search_window(&mailbox, st.floor_uid, cursor, &query.text, page.limit + 1).await.ok()?;
        rows.retain(|r| sc.unread.is_none_or(|u| r.unread == u) && sc.starred.is_none_or(|s| r.starred == s));
        let more = rows.len() > page.limit;
        rows.truncate(page.limit);
        let next = if more { rows.last().map(|r| r.uid.to_string()) } else { None };
        Some(Page { items: summaries(&store, &rows).await.ok()?, next })
    }
}
