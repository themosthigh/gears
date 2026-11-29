// DUMMY
//! Progressive loading: the cursor chain, the generation guard and the
//! scroll trigger, kept free of widgets so they can be unit-tested.

use crate::mail::{MailError, MessageSummary, Page, PageRequest};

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
    /// Saved rows are on screen while the server's answer is on its way.
    Updating,
    End,
    Failed,
    /// Auto-loading stopped; the user can continue by hand.
    More,
}

/// Shown when the server cannot be reached but saved rows are on screen.
pub const OFFLINE_TOAST: &str = "Can't reach Gmail. Showing saved mail.";

/// Result of [`Pager::arrive`] and [`Pager::arrive_cached`].
#[derive(Debug)]
pub enum Arrived {
    /// Belongs to a previous view, account or search; drop it.
    Stale,
    /// Rows to append to the list.
    Items(Vec<MessageSummary>),
    /// The server's first page: it replaces the saved rows shown so far.
    Replace(Vec<MessageSummary>),
    Failed(String),
    /// The server failed but saved rows stay; the text is for a toast.
    Kept(String),
}

#[derive(Default)]
pub struct Pager {
    epoch: u64,
    next: Option<String>,
    loading: bool,
    failed: bool,
    done: bool,
    streak: u32,
    /// Rows from the cache are on screen and the server has not answered yet.
    provisional: bool,
    /// The next first page must reach the server even if a sync just ran.
    refresh: bool,
}

impl Pager {
    /// Starts over at the first page; answers for older generations are ignored.
    pub fn reset(&mut self) {
        *self = Pager { epoch: self.epoch + 1, ..Pager::default() };
    }

    /// Like [`Self::reset`], for the refresh button.
    pub fn refresh(&mut self) {
        self.reset();
        self.refresh = true;
    }

    /// [`Self::refresh`] while the rows of the first page stay on screen: they
    /// count as saved rows, so the answer is compared with them instead of
    /// replacing a list that was blanked out.
    pub fn refresh_keeping_rows(&mut self) {
        self.refresh();
        self.provisional = true;
    }

    pub fn generation(&self) -> u64 {
        self.epoch
    }

    /// Live rows may be spliced in: this is still the list generation `epoch`
    /// asked about, no page is in flight and no saved rows await the server.
    pub fn live_ok(&self, epoch: u64) -> bool {
        epoch == self.epoch && !self.loading && !self.provisional
    }

    /// The first page (a reload or refresh, not scrolling) is in flight. Every
    /// answer, failures included, and every reset clears it.
    pub fn reloading(&self) -> bool {
        self.loading && self.next.is_none()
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
        // A retry of a failed first page is a refresh too.
        let refresh = std::mem::take(&mut self.refresh) || (self.failed && self.next.is_none());
        self.loading = true;
        self.failed = false;
        self.streak = if auto { self.streak + 1 } else { 0 };
        Some((self.epoch, PageRequest { cursor: self.next.clone(), limit: PAGE_SIZE, refresh }))
    }

    /// The user scrolled: automatic loading may continue.
    pub fn user_scrolled(&mut self) {
        self.streak = 0;
    }

    /// Saved rows for the first page, which arrive before the server's. An
    /// empty or missing page is not shown: it would look like an empty mailbox.
    pub fn arrive_cached(&mut self, epoch: u64, page: Option<Page<MessageSummary>>) -> Arrived {
        match page {
            _ if epoch != self.epoch => Arrived::Stale,
            Some(p) if !p.items.is_empty() && self.loading && self.next.is_none() && !self.provisional => {
                self.provisional = true;
                Arrived::Items(p.items)
            }
            _ => Arrived::Items(vec![]),
        }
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
                if std::mem::take(&mut self.provisional) { Arrived::Replace(page.items) } else { Arrived::Items(page.items) }
            }
            Err(e) => {
                self.failed = true;
                // NOTE: stays provisional, so a retry's answer replaces the saved rows.
                match (self.provisional, MailError::of(&e)) {
                    (true, Some(MailError::Network(_))) => Arrived::Kept(OFFLINE_TOAST.into()),
                    (true, _) => Arrived::Kept(e.to_string()),
                    (false, _) => Arrived::Failed(e.to_string()),
                }
            }
        }
    }

    pub fn footer(&self, has_rows: bool) -> FooterState {
        if self.loading && self.provisional {
            FooterState::Updating
        } else if self.loading {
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

#[cfg(test)]
#[path = "paging_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "paging_reload_tests.rs"]
mod reload_tests;
