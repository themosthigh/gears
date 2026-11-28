// DUMMY
//! Live mail: new rows join the top of the open list without a reload.
//!
//! The source ticks when its cache learned of a change; the first page is
//! then read again from local data and only the rows above the ones already
//! shown are inserted. Rows, scroll position and selection stay as they are.

use std::collections::HashSet;
use std::sync::Arc;

use futures::StreamExt;
use relm4::prelude::*;
use tokio_util::sync::CancellationToken;

use super::first_page::Delta;
use super::paging::PAGE_SIZE;
use super::state::{Cmd, Load, MessageList, Out};
use crate::auth::Account;
use crate::mail::{MailQuery, MailSource, MessageSummary, Page, PageRequest};

/// Splices the rows of `fresh` that are not shown yet in front of `all`.
///
/// `fresh` is the newest-first first page. Rows count as new until the first
/// one already in `all` (the boundary): anything after it was not missed, it
/// is only a row whose flags changed, and the list keeps its own copy.
/// Returns the ids added; `all` is untouched when there are none.
pub fn apply_head(all: &mut Vec<MessageSummary>, fresh: Vec<MessageSummary>) -> Delta {
    let known: HashSet<&str> = all.iter().map(|m| m.id.as_str()).collect();
    let new: Vec<MessageSummary> = fresh.into_iter().take_while(|m| !known.contains(m.id.as_str())).collect();

    let added: Vec<String> = new.iter().map(|m| m.id.clone()).collect();
    all.splice(0..0, new);
    Delta { added, ..Delta::default() }
}

/// True when splicing would leave the list wrong, so it must start over:
/// - `fresh` shares no row with `all` although `all` has rows: more mail
///   arrived than one page holds, so the rows between are unknown.
/// - A new row belongs to a conversation of several messages: the list shows
///   one row per conversation, so this is probably a reply that replaces an
///   older row already shown, and rows carry no thread id to find it by.
// TODO: carry the thread id on `MessageSummary` and swap the row in place, so
// a reply does not cost a reload of the list.
pub fn has_gap(all: &[MessageSummary], fresh: &[MessageSummary]) -> bool {
    if all.is_empty() || fresh.is_empty() {
        return false;
    }
    let known: HashSet<&str> = all.iter().map(|m| m.id.as_str()).collect();
    let new: Vec<&MessageSummary> = fresh.iter().take_while(|m| !known.contains(m.id.as_str())).collect();

    new.len() == fresh.len() || new.iter().any(|m| m.thread_count > 1)
}

/// Whether the list takes live rows at all: not while the user searches,
/// because the rows on screen are then an answer to the search text.
pub fn should_apply(query: &str, applied_text: &str) -> bool {
    query.trim().is_empty() && applied_text.trim().is_empty()
}

/// The first page from local data; the source's own answer when it has no
/// cache (sources without one are in memory, so that costs no network).
async fn head_page(source: &Arc<dyn MailSource>, acct: &Account, view: &str, query: MailQuery) -> Option<Page<MessageSummary>> {
    let req = PageRequest { cursor: None, limit: PAGE_SIZE, refresh: false };
    match source.cached_messages(acct, view, req.clone(), query.clone()).await {
        Some(page) => Some(page),
        None => source.messages(acct, view, req, query).await.ok(),
    }
}

impl MessageList {
    /// Watches the open view; replaces the watcher of the previous one.
    pub(super) fn start_live(&mut self, sender: &ComponentSender<Self>) {
        if let Some(old) = self.live.take() {
            old.cancel();
        }
        let Some(acct) = self.account.clone() else { return };

        let token = CancellationToken::new();
        self.live = Some(token.clone());
        let (source, view) = (self.source.clone(), self.view.clone());

        sender.command(move |out, shutdown| {
            let watching = async move {
                let Some(mut ticks) = source.watch(&acct, &view).await else { return };
                while ticks.next().await.is_some() {
                    out.emit(Cmd::Live);
                }
            };
            // NOTE: stops with the view (token) and with the component (shutdown).
            shutdown.register(async move {
                tokio::select! {
                    _ = token.cancelled() => {}
                    _ = watching => {}
                }
            })
            .drop_on_shutdown()
        });
    }

    /// A tick: read the first page again, unless the list is busy.
    pub(super) fn on_live(&mut self, sender: &ComponentSender<Self>) {
        let epoch = self.pager.generation();
        let Some(acct) = self.account.clone() else { return };
        if !self.live_ready(epoch) {
            return;
        }

        let (source, view, query) = (self.source.clone(), self.view.clone(), self.source_query());
        sender.oneshot_command(async move { Cmd::LivePage(epoch, head_page(&source, &acct, &view, query).await) });
    }

    /// The first page of a tick arrived; returns true when rows were added.
    pub(super) fn on_live_page(&mut self, epoch: u64, page: Option<Page<MessageSummary>>, sender: &ComponentSender<Self>) -> bool {
        // NOTE: checked again here, the list may have changed while the page was read.
        let Some(page) = page.filter(|_| self.live_ready(epoch)) else { return false };

        if has_gap(&self.all, &page.items) {
            // Too much arrived at once: reload, keeping the rows on screen when it is short.
            self.restart(sender, true);
            return false;
        }

        let delta = apply_head(&mut self.all, page.items);
        if delta.added.is_empty() {
            return false;
        }
        // Rows the user can still take back moved down with everything else.
        self.ops.values_mut().for_each(|o| o.undo.shift(delta.added.len()));

        self.load = Load::Ready;
        self.dirty = true;
        let _ = sender.output(Out::NewMail);
        true
    }

    /// Settled, unsearched and still the list `epoch` was asked for.
    fn live_ready(&self, epoch: u64) -> bool {
        matches!(self.load, Load::Ready) && self.pager.live_ok(epoch) && should_apply(&self.query, &self.applied_text)
    }
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
