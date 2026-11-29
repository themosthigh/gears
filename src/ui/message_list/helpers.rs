// DUMMY
//! Small derived values and resets of the list model.

use std::rc::Rc;
use std::sync::Arc;

use relm4::prelude::*;

use super::actions::{self, Act};
use super::filter::{self, FilterSwitcher};
use super::footer::Footer;
use super::paging::PAGE_SIZE;
use super::toolbar::SelectionToolbar;
use super::state::{Load, MessageList};
use crate::mail::{BulkAction, Filter, MailQuery, MailSource, MessageSummary};

impl MessageList {
    pub(super) fn new(
        source: Arc<dyn MailSource>,
        switcher: Controller<FilterSwitcher>,
        sender: &ComponentSender<Self>,
    ) -> Self {
        MessageList {
            // NOTE: gated on capabilities, so a source that only does flags still works.
            read_only: !source.capabilities().move_,
            flags: source.capabilities().flags,
            server_filters: source.server_side_filters(),
            source,
            account: None,
            scope: Default::default(),
            view: "inbox".into(),
            view_name: "Inbox".into(),
            all: vec![],
            filter: Filter::All,
            query: String::new(),
            applied_text: String::new(),
            search_seq: 0,
            search_open: false,
            selected: None,
            selection: Default::default(),
            selecting: Rc::default(),
            folders: vec![],
            load: Load::Loading,
            pager: Default::default(),
            ops: Default::default(),
            deferred: Default::default(),
            next_op: 0,
            days: Rc::default(),
            rows: vec![],
            dirty: false,
            switcher,
            toolbar: SelectionToolbar::new(sender),
            footer: Footer::new(sender),
            live: None,
            reported_busy: false,
        }
    }

    pub(super) fn visible(&self) -> Vec<MessageSummary> {
        if self.server_filters {
            // The source already narrowed the rows down.
            return self.all.clone();
        }
        filter::apply(&self.all, self.filter, &self.query)
    }

    /// What the source is asked for; plain "everything" when the UI filters.
    pub(super) fn source_query(&self) -> MailQuery {
        if self.server_filters {
            MailQuery { filter: self.filter, text: self.applied_text.trim().to_string() }
        } else {
            MailQuery::default()
        }
    }

    pub(super) fn page(&self) -> &'static str {
        match &self.load {
            Load::Loading => "loading",
            Load::Failed(_) => "error",
            // More pages may still bring matches, so keep the list (and its footer).
            Load::Ready if self.visible().is_empty() && self.pager.done() => "empty",
            Load::Ready => "list",
        }
    }

    pub(super) fn error(&self) -> &str {
        match &self.load {
            Load::Failed(e) => e,
            _ => "",
        }
    }

    /// Back to the first page, dropping rows, selection and pending undos.
    pub(super) fn reset(&mut self, sender: &ComponentSender<Self>) {
        self.restart(sender, false);
    }

    /// Forgets what belonged to the previous account: the filter (model and
    /// switcher buttons), the folder list "Move to" offers and the open message.
    pub(super) fn reset_for_account(&mut self) {
        self.filter = Filter::All;
        self.switcher.emit(super::filter::Reset);
        self.folders.clear();
        self.selection.clear();
        self.selected = None;
        self.ops.clear();
        self.deferred.clear();
        self.dirty = true;
    }

    /// [`Self::reset`]; `refresh` makes the server be asked even if it was just.
    pub(super) fn restart(&mut self, sender: &ComponentSender<Self>, refresh: bool) {
        self.ops.clear();

        // NOTE: a refresh of a list that is one page long keeps its rows: the
        // answer is compared with them and only differences are applied.
        let keep = refresh && matches!(self.load, Load::Ready) && !self.all.is_empty() && self.all.len() <= PAGE_SIZE;
        if keep {
            self.pager.refresh_keeping_rows();
        } else {
            self.selection.clear();
            self.all.clear();
            self.load = Load::Loading;
            self.dirty = true;
            if refresh { self.pager.refresh() } else { self.pager.reset() }
        }
        self.load_more(sender, false);
    }

    pub(super) fn update_all(&mut self, id: &str, f: impl FnOnce(&mut MessageSummary)) {
        if let Some(m) = self.all.iter_mut().find(|m| m.id == id) {
            f(m);
            self.dirty = true;
        }
    }

    /// Selected rows (visible ones), for availability checks.
    pub(super) fn rows_of<'a>(&'a self, ids: &[String]) -> Vec<&'a MessageSummary> {
        self.all.iter().filter(|m| ids.contains(&m.id)).collect()
    }

    pub(super) fn selected_rows(&self) -> Vec<&MessageSummary> {
        self.all.iter().filter(|m| self.selection.contains(&m.id)).collect()
    }

    pub(super) fn selected_ids(&self) -> Vec<String> {
        self.selection.ordered(&self.visible())
    }

    pub(super) fn resolve(&self, act: &Act, ids: &[String]) -> BulkAction {
        actions::resolve(act, &self.view, &self.rows_of(ids))
    }
}
