// DUMMY
//! Model and messages of the message list pane.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use relm4::prelude::*;

use super::actions::{self, Act, Undo};
use super::filter::{self, Filter, FilterSwitcher};
use super::footer::Footer;
use super::paging::Pager;
use super::row::RowHandle;
use super::selection::{SelectKind, Selection};
use super::toolbar::SelectionToolbar;
use crate::auth::Account;
use crate::mail::{BulkAction, Folder, MailSource, MessageSummary, Page};

pub(super) enum Load {
    Loading,
    Failed(String),
    Ready,
}

/// A change that was applied locally and may still be undone or rolled back.
pub(super) struct Op {
    /// Pager generation the rows belonged to; a newer one cannot take them back.
    pub epoch: u64,
    pub action: BulkAction,
    pub ids: Vec<String>,
    pub undo: Undo,
    pub unread_delta: i32,
}

pub struct MessageList {
    pub(super) source: Arc<dyn MailSource>,
    pub(super) account: Option<Account>,
    pub(super) view: String,
    pub(super) view_name: String,
    /// Every row loaded so far, in source order. Filters apply on top.
    pub(super) all: Vec<MessageSummary>,
    pub(super) filter: Filter,
    pub(super) query: String,
    pub(super) search_open: bool,
    /// The message open in the reader.
    pub(super) selected: Option<String>,
    pub(super) selection: Selection,
    /// Mirror of "something is selected" for the Esc shortcut.
    pub(super) selecting: Rc<Cell<bool>>,
    pub(super) folders: Vec<Folder>,
    pub(super) load: Load,
    /// Cursor, generation counter and in-flight guard of the paged loading.
    pub(super) pager: Pager,
    pub(super) ops: HashMap<u64, Op>,
    pub(super) next_op: u64,
    /// Row id -> day heading, read by the list's header function.
    pub(super) days: Rc<RefCell<HashMap<String, String>>>,
    pub(super) rows: Vec<RowHandle>,
    /// Set when rows must be reconciled in `update_with_view`.
    pub(super) dirty: bool,
    pub(super) switcher: Controller<FilterSwitcher>,
    pub(super) toolbar: SelectionToolbar,
    pub(super) footer: Footer,
}

#[derive(Debug)]
pub enum Msg {
    Show { account: Account, view: String, name: String },
    Refresh,
    SearchToggled(bool),
    SearchChanged(String),
    FilterChanged(Filter),
    Activated(String),
    /// From the reader, so the row follows the star / unread toggles.
    SetStar(String, bool),
    SetUnread(String, bool),
    OpenSearch,
    ToggleSidebar,

    /// Checkbox click; Shift extends from the last one.
    RowCheck { id: String, shift: bool },
    SelectAll,
    SelectKind(SelectKind),
    ToggleAll,
    ClearSelection,

    /// Toolbar button: acts on the selection.
    Act(Act),
    /// Context menu entry: acts on the given rows.
    ActOn { act: Act, ids: Vec<String> },
    /// The user confirmed a destructive action.
    Confirmed { action: BulkAction, ids: Vec<String> },
    Undo(u64),
    Menu { id: String, x: f64, y: f64, touch: bool },
    ReplyTo(String),

    /// From the scroll adjustment; `user` is false for layout changes.
    NearBottom { near: bool, user: bool },
    LoadMore,
}

#[derive(Debug)]
pub enum Out {
    ToggleSidebar,
    Selected(MessageSummary),
    /// The open message left the list.
    Cleared,
    /// The open message changed flags; the reader follows.
    Updated(MessageSummary),
    Reply,
    /// `undo` is the operation to restore when the button is pressed.
    Toast { text: String, undo: Option<u64> },
    /// Unread count of `view` changed, for the sidebar.
    UnreadDelta { view: String, delta: i32 },
}

#[derive(Debug)]
pub enum Cmd {
    Page(u64, anyhow::Result<Page<MessageSummary>>),
    Folders(String, anyhow::Result<Vec<Folder>>),
    Applied(u64, anyhow::Result<()>),
    /// Result of the best-effort server side undo.
    Reverted(anyhow::Result<()>),
}

impl MessageList {
    pub(super) fn visible(&self) -> Vec<MessageSummary> {
        filter::apply(&self.all, self.filter, &self.query)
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
        self.selection.clear();
        self.all.clear();
        self.ops.clear();
        self.load = Load::Loading;
        self.dirty = true;
        self.pager.reset();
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
