// DUMMY
//! Model and messages of the message list pane.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use relm4::prelude::*;

use super::actions::{Act, Undo};
use super::filter::FilterSwitcher;
use super::footer::Footer;
use super::paging::Pager;
use super::row::RowHandle;
use super::scope::Scope;
use super::selection::{SelectKind, Selection};
use super::toolbar::SelectionToolbar;
use crate::auth::Account;
use crate::mail::{ApplyReport, BulkAction, Filter, Folder, MailSource, Moved, MessageSummary, Page};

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
    /// Share of `unread_delta` per id, for a partial rollback.
    pub deltas: HashMap<String, i32>,
    /// What the server accepted, with where each message went. Empty until it answers.
    pub done: Vec<Moved>,
}

pub struct MessageList {
    pub(super) source: Arc<dyn MailSource>,
    pub(super) account: Option<Account>,
    /// Account and view of the rows on screen; tells a view change from an account switch.
    pub(super) scope: Scope,
    pub(super) view: String,
    pub(super) view_name: String,
    /// Every row loaded so far, in source order. Filters apply on top.
    pub(super) all: Vec<MessageSummary>,
    pub(super) filter: Filter,
    /// What the search box holds right now.
    pub(super) query: String,
    /// The search text the loaded rows were asked for (server side filters).
    pub(super) applied_text: String,
    /// Counts typing bursts; only the last one of a burst runs its search.
    pub(super) search_seq: u64,
    /// The source cannot move or delete mail: those actions are disabled.
    pub(super) read_only: bool,
    /// Read, unread and star persist (`Caps::flags`); opening a row marks it read.
    pub(super) flags: bool,
    /// The source applies `filter` and the search text itself.
    pub(super) server_filters: bool,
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
    /// Undo pressed before the server answered: (action, view) to reverse once it does.
    pub(super) deferred: HashMap<u64, (BulkAction, String)>,
    pub(super) next_op: u64,
    /// Row id -> day heading, read by the list's header function.
    pub(super) days: Rc<RefCell<HashMap<String, String>>>,
    pub(super) rows: Vec<RowHandle>,
    /// Set when rows must be reconciled in `update_with_view`.
    pub(super) dirty: bool,
    pub(super) switcher: Controller<FilterSwitcher>,
    pub(super) toolbar: SelectionToolbar,
    pub(super) footer: Footer,
    /// Stops the watcher of the open view (see `live.rs`).
    pub(super) live: Option<tokio_util::sync::CancellationToken>,
    /// What the sidebar was last told about a reload in flight.
    pub(super) reported_busy: bool,
}

#[derive(Debug)]
pub enum Msg {
    Show { account: Account, view: String, name: String },
    Refresh,
    SearchToggled(bool),
    /// The header's search button: opens the bar, or closes it when open.
    ToggleSearch,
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
    /// Live mail was added to the list; the sidebar badges are out of date.
    NewMail,
    /// The first page is (or stopped being) loaded; drives the refresh button.
    Busy(bool),
}

#[derive(Debug)]
pub enum Cmd {
    /// Saved rows of the first page, ahead of the server's answer.
    Cached(u64, Option<Page<MessageSummary>>),
    Page(u64, anyhow::Result<Page<MessageSummary>>),
    Folders(String, anyhow::Result<Vec<Folder>>),
    /// The search box rested for the debounce time; carries its burst number.
    SearchDue(u64),
    Applied(u64, anyhow::Result<ApplyReport>),
    /// Result of the best-effort server side undo.
    Reverted(anyhow::Result<()>),
    /// The source says mail may have arrived in the open view.
    Live,
    /// The first page read after a [`Cmd::Live`], for the list of that generation.
    LivePage(u64, Option<Page<MessageSummary>>),
}
