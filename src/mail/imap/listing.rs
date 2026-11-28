// DUMMY
//! Folders, unread counts and message pages, as operations on a session.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mail_parser::MessageParser;

use super::cache::UidCache;
use super::folders::{FolderMap, Target};
use super::pool::Ctx;
use super::raw::RawFetch;
use super::search::{self, TextMode};
use super::session::FetchItems;
use super::{dates, paging, summary, threads};
use crate::mail::{Folder, MailError, MailQuery, MessageSummary, Page, PageRequest};

pub async fn folders(mut c: Ctx<'_>) -> Result<Vec<Folder>, MailError> {
    // Always lists again: this is also what picks up new labels.
    Ok(c.refresh_folders().await?.folders())
}

/// Maps a view id to its mailbox, listing again once if it is unknown (a
/// label may have been created since the last listing).
async fn target(c: &mut Ctx<'_>, view: &str) -> Result<(FolderMap, Target), MailError> {
    let map = c.folder_map().await?;
    match map.resolve(view, &dates::imap_today()) {
        Err(MailError::NotFound) => {
            let map = c.refresh_folders().await?;
            let t = map.resolve(view, &dates::imap_today())?;
            Ok((map, t))
        }
        Ok(t) => Ok((map, t)),
        Err(e) => Err(e),
    }
}

/// Unread messages per sidebar id. STATUS is cheap; Today and Starred need a search.
pub async fn unread(mut c: Ctx<'_>) -> Result<HashMap<String, u32>, MailError> {
    let map = c.folder_map().await?;
    let mut out = HashMap::new();

    let ids = ["all", "inbox"].into_iter().map(String::from).chain(map.entries.iter().map(|e| e.id.clone()));
    for id in ids {
        let Some(mailbox) = map.mailbox_of(&id) else { continue };
        match c.session.unseen(&mailbox).await {
            Ok(n) => {
                out.insert(id, n);
            }
            // One odd mailbox must not hide the other counts.
            Err(e) if !e.is_retryable() => {}
            Err(e) => return Err(e),
        }
    }

    c.session.examine(&map.all_mail, false).await?;
    let today = format!("UNSEEN SINCE {}", dates::imap_today());
    out.insert("today".into(), c.session.uid_search(&today).await?.len() as u32);
    out.insert("starred".into(), c.session.uid_search("UNSEEN FLAGGED").await?.len() as u32);
    Ok(out)
}

/// UIDs matching the view and the query, newest first.
async fn search_uids(c: &mut Ctx<'_>, t: &Target, q: &MailQuery) -> Result<Vec<u32>, MailError> {
    let raw = search::criteria(&t.criteria, q, TextMode::GmailRaw);
    match c.session.uid_search(&raw).await {
        // NOTE: X-GM-RAW is Gmail only; the server refusing it falls back to TEXT.
        Err(MailError::Protocol(_)) if !q.text.trim().is_empty() => {
            c.session.uid_search(&search::criteria(&t.criteria, q, TextMode::Text)).await
        }
        other => other,
    }
}

pub struct PageArgs<'a> {
    pub view: &'a str,
    pub page: &'a PageRequest,
    pub query: &'a MailQuery,
    pub me: &'a str,
    pub cache: &'a UidCache,
    pub cache_key: &'a str,
}

pub async fn page(mut c: Ctx<'_>, a: &PageArgs<'_>) -> Result<Page<MessageSummary>, MailError> {
    let (map, target) = target(&mut c, a.view).await?;

    // The first page is also what "refresh" asks for: always ask the server.
    let first = a.page.cursor.is_none();
    c.session.examine(&target.mailbox, first).await?;

    let cached = if first { None } else { a.cache.get(a.cache_key) };
    let uids = match cached {
        Some(u) => u,
        None => {
            let u = Arc::new(search_uids(&mut c, &target, a.query).await?);
            a.cache.put(a.cache_key.to_string(), u.clone());
            u
        }
    };

    let (wanted, next) = paging::slice(&uids, a.page.cursor.as_deref(), a.page.limit)?;
    let mut fetched = c.session.uid_fetch(&wanted, FetchItems::Summary).await?;
    // The server answers in any order; the list is newest first.
    fetched.sort_by_key(|f| std::cmp::Reverse(f.uid));

    let mut items: Vec<MessageSummary> = fetched.iter().map(|f| summary::summary(f, &target.mailbox)).collect();
    let thrids: Vec<Option<u64>> = fetched.iter().map(|f| f.thrid).collect();

    // Conversation data is a nicety: only a dead connection fails the page.
    match with_threads(&mut c, &map, &mut items, &thrids, a.me).await {
        Err(e) if e.is_retryable() => return Err(e),
        _ => {}
    }
    Ok(Page { items, next })
}

/// Counts and names the conversations of a page, looking in All Mail.
async fn with_threads(
    c: &mut Ctx<'_>,
    map: &FolderMap,
    items: &mut [MessageSummary],
    thrids: &[Option<u64>],
    me: &str,
) -> Result<(), MailError> {
    let unique: Vec<u64> = {
        let mut seen = HashSet::new();
        thrids.iter().flatten().copied().filter(|t| seen.insert(*t)).collect()
    };
    if unique.is_empty() {
        return Ok(());
    }

    c.session.examine(&map.all_mail, false).await?;
    let members = c.session.thread_members(&unique).await?;

    let wanted = threads::uids_to_name(&members);
    let senders = senders_of(c, &wanted).await?;
    threads::apply(items, thrids, &members, &senders, me);
    Ok(())
}

pub(super) async fn senders_of(c: &mut Ctx<'_>, uids: &[u32]) -> Result<HashMap<u32, (String, String)>, MailError> {
    let mut out = HashMap::new();
    for f in c.session.uid_fetch(uids, FetchItems::Senders).await? {
        out.insert(f.uid, sender_of(&f));
    }
    Ok(out)
}

fn sender_of(f: &RawFetch) -> (String, String) {
    match MessageParser::default().parse(&f.header) {
        Some(m) => summary::sender(&m, f),
        None => (String::new(), String::new()),
    }
}
