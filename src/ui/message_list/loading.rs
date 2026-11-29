// DUMMY
//! Loading pages into the list: saved rows first, then the server's answer.

use relm4::prelude::*;

use std::time::Instant;

use super::first_page;
use super::paging::Arrived;
use super::state::{Cmd, Load, MessageList, Out};
use crate::mail::{MessageSummary, Page};

impl MessageList {
    /// Tells the sidebar when a reload starts or ends; silent when unchanged.
    pub(super) fn report_busy(&mut self, sender: &ComponentSender<Self>) {
        let busy = self.pager.reloading();
        if std::mem::replace(&mut self.reported_busy, busy) != busy {
            let _ = sender.output(Out::Busy(busy));
        }
    }

    /// Requests the next page unless one is pending or the list ended. The
    /// first page is answered twice: saved rows at once, then the server's.
    pub(super) fn load_more(&mut self, sender: &ComponentSender<Self>, auto: bool) {
        let Some(acct) = self.account.clone() else { return };
        let Some((epoch, req)) = self.pager.request(auto) else { return };

        let (view, source, query) = (self.view.clone(), self.source.clone(), self.source_query());
        sender.command(move |out, _| async move {
            let first = req.cursor.is_none();
            if first {
                let began = Instant::now();
                let saved = source.cached_messages(&acct, &view, req.clone(), query.clone()).await;
                // NOTE: counts and milliseconds only, never what the rows say.
                tracing::debug!(target: "gears::cache", rows = saved.as_ref().map_or(0, |p| p.items.len()), ms = began.elapsed().as_millis() as u64, "saved first page");
                out.emit(Cmd::Cached(epoch, saved));
            }
            let began = Instant::now();
            let fresh = source.messages(&acct, &view, req, query).await;
            if first {
                tracing::debug!(target: "gears::cache", ok = fresh.is_ok(), ms = began.elapsed().as_millis() as u64, "server first page");
            }
            out.emit(Cmd::Page(epoch, fresh));
        });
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
    pub(super) fn on_page(&mut self, epoch: u64, res: anyhow::Result<Page<MessageSummary>>, sender: &ComponentSender<Self>) -> bool {
        let first = matches!(self.load, Load::Loading);
        let arrived = self.pager.arrive(epoch, res);
        self.apply(arrived, first, sender)
    }

    /// Applies saved rows that arrived ahead of the server's page.
    pub(super) fn on_cached(&mut self, epoch: u64, page: Option<Page<MessageSummary>>, sender: &ComponentSender<Self>) -> bool {
        let arrived = self.pager.arrive_cached(epoch, page);
        self.apply(arrived, false, sender)
    }

    fn apply(&mut self, arrived: Arrived, first: bool, sender: &ComponentSender<Self>) -> bool {
        match arrived {
            Arrived::Stale => return false,
            Arrived::Items(items) if items.is_empty() => {}
            Arrived::Items(items) => {
                self.all.extend(items);
                self.load = Load::Ready;
                self.dirty = true;
            }
            Arrived::Replace(items) => {
                self.load = Load::Ready;
                let delta = first_page::diff(&self.all, &items);
                tracing::debug!(
                    target: "gears::cache", identical = delta.is_empty(), added = delta.added.len(),
                    removed = delta.removed.len(), changed = delta.changed.len(), "server page against saved rows"
                );

                // The saved rows were right: leave rows, scroll and selection alone.
                if !delta.is_empty() {
                    self.selection.retain_visible(&items);
                    self.all = items;
                    self.dirty = true;
                }
            }
            // The saved rows stay on screen; say why they may be out of date.
            Arrived::Kept(text) => {
                let _ = sender.output(Out::Toast { text, undo: None });
            }
            // A failed first page replaces the list; later ones only the footer.
            Arrived::Failed(e) if first => self.load = Load::Failed(e),
            Arrived::Failed(_) => {}
        }
        true
    }
}
