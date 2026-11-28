// DUMMY
//! Progressive loading: the cursor chain, the generation guard and the
//! scroll trigger, kept free of widgets so they can be unit-tested.

use relm4::prelude::*;

use super::state::{Cmd, Load, MessageList};
use crate::mail::{MessageSummary, Page, PageRequest};

/// Rows requested per page.
pub const PAGE_SIZE: usize = 30;
/// Consecutive pages loaded without the user scrolling (the filtered list is
/// still short); after this a "Load more" button takes over.
pub const MAX_AUTO_PAGES: u32 = 8;

/// What the list footer shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FooterState {
    Hidden,
    Loading,
    End,
    Failed,
    /// Auto-loading stopped; the user can continue by hand.
    More,
}

/// Result of [`Pager::arrive`].
#[derive(Debug)]
pub enum Arrived {
    /// Belongs to a previous view, account or search; drop it.
    Stale,
    Items(Vec<MessageSummary>),
    Failed(String),
}

#[derive(Default)]
pub struct Pager {
    epoch: u64,
    next: Option<String>,
    loading: bool,
    failed: bool,
    done: bool,
    streak: u32,
}

impl Pager {
    /// Starts over at the first page; answers for older generations are ignored.
    pub fn reset(&mut self) {
        *self = Pager { epoch: self.epoch + 1, ..Pager::default() };
    }

    pub fn generation(&self) -> u64 {
        self.epoch
    }

    pub fn done(&self) -> bool {
        self.done
    }

    /// The next request, or `None` when one is in flight, the list ended, or
    /// an automatic load must not go on (failed, or too many in a row).
    /// `auto` loads come from layout changes; the others from user actions.
    pub fn request(&mut self, auto: bool) -> Option<(u64, PageRequest)> {
        if self.loading || self.done || (auto && (self.failed || self.streak >= MAX_AUTO_PAGES)) {
            return None;
        }
        self.loading = true;
        self.failed = false;
        self.streak = if auto { self.streak + 1 } else { 0 };
        Some((self.epoch, PageRequest { cursor: self.next.clone(), limit: PAGE_SIZE }))
    }

    /// The user scrolled: automatic loading may continue.
    pub fn user_scrolled(&mut self) {
        self.streak = 0;
    }

    pub fn arrive(&mut self, epoch: u64, res: anyhow::Result<Page<MessageSummary>>) -> Arrived {
        if epoch != self.epoch {
            return Arrived::Stale;
        }
        self.loading = false;
        match res {
            Ok(page) => {
                self.done = page.next.is_none();
                self.next = page.next;
                Arrived::Items(page.items)
            }
            Err(e) => {
                self.failed = true;
                Arrived::Failed(e.to_string())
            }
        }
    }

    pub fn footer(&self, has_rows: bool) -> FooterState {
        if self.loading {
            FooterState::Loading
        } else if self.failed {
            FooterState::Failed
        } else if self.done {
            if has_rows { FooterState::End } else { FooterState::Hidden }
        } else if self.streak >= MAX_AUTO_PAGES {
            FooterState::More
        } else {
            FooterState::Hidden
        }
    }
}

/// Within 1.5 viewports of the end. An unrealised list (no page height) is
/// never "near", so a hidden list cannot trigger loads.
pub fn near_bottom(value: f64, page: f64, upper: f64) -> bool {
    page > 0.0 && upper - (value + page) <= 1.5 * page
}

impl MessageList {
    /// Requests the next page unless one is pending or the list ended.
    pub(super) fn load_more(&mut self, sender: &ComponentSender<Self>, auto: bool) {
        let Some(acct) = self.account.clone() else { return };
        let Some((epoch, req)) = self.pager.request(auto) else { return };

        let (view, source, query) = (self.view.clone(), self.source.clone(), self.source_query());
        sender.oneshot_command(async move { Cmd::Page(epoch, source.messages(&acct, &view, req, query).await) });
    }

    /// NOTE: with server side filters (IMAP) every page is already filtered
    /// and searched over the whole mailbox. Otherwise only loaded rows are
    /// filtered locally, so a filter that leaves nothing visible keeps paging
    /// (up to [`MAX_AUTO_PAGES`]) to let the list fill up.
    pub(super) fn auto_fill(&mut self, sender: &ComponentSender<Self>) {
        if matches!(self.load, Load::Ready) && self.visible().is_empty() {
            self.load_more(sender, true);
        }
    }

    /// Applies a page answer; returns false when it was stale.
    pub(super) fn on_page(&mut self, epoch: u64, res: anyhow::Result<Page<MessageSummary>>) -> bool {
        let first = matches!(self.load, Load::Loading);
        match self.pager.arrive(epoch, res) {
            Arrived::Stale => return false,
            Arrived::Items(items) => {
                self.all.extend(items);
                self.load = Load::Ready;
                self.dirty = true;
            }
            // A failed first page replaces the list; later ones only the footer.
            Arrived::Failed(e) if first => self.load = Load::Failed(e),
            Arrived::Failed(_) => {}
        }
        true
    }
}

#[cfg(test)]
#[path = "paging_tests.rs"]
mod tests;
