// DUMMY
//! Plain data the UI renders. No widget or protocol types in here.

use serde::{Deserialize, Serialize};

/// A sidebar entry: smart view (All Mail, Inbox, Today, Starred) or folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub icon: &'static str,
    pub unread: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MessageSummary {
    pub id: String,
    /// Display name of the sender.
    pub from: String,
    pub from_addr: String,
    pub subject: String,
    /// Group heading in the list, e.g. "Friday, May 22".
    pub day: String,
    /// Short time shown on the row, e.g. "22:31".
    pub time: String,
    pub snippet: String,
    pub starred: bool,
    pub unread: bool,
    /// Messages in the conversation; the list shows it when above 1.
    pub thread_count: usize,
    /// Short names of everyone in the thread, e.g. "Ana, me".
    pub participants: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub summary: MessageSummary,
    pub to: String,
    /// Plain text. Paragraphs are separated by blank lines and lines
    /// starting with `> ` form a quote block.
    // TODO: real HTML bodies and inline images need a web view.
    pub body: String,
    /// The whole conversation, oldest first. The last entry is `body`.
    pub thread: Vec<ThreadMessage>,
}

/// One message inside a conversation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThreadMessage {
    pub id: String,
    pub from: String,
    pub from_addr: String,
    pub to: String,
    /// Display date, e.g. "Friday, May 22, 22:31".
    pub date: String,
    pub body: String,
    /// Sent by the active account.
    pub is_me: bool,
}

/// A change applied to several messages at once.
#[derive(Clone, Debug, PartialEq)]
pub enum BulkAction {
    Archive,
    Spam,
    NotSpam,
    Trash,
    DeleteForever,
    MarkRead,
    MarkUnread,
    Star,
    Unstar,
    /// Destination folder id.
    MoveTo(String),
}

/// The list switcher: which rows of a view to keep.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Read,
    Unread,
    Starred,
}

/// What a source should narrow a listing to; composes with the view.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MailQuery {
    pub filter: Filter,
    /// Free text from the header search; empty means no search.
    pub text: String,
}

/// Asks for one page of a listing.
#[derive(Clone, Debug, PartialEq)]
pub struct PageRequest {
    /// Opaque; `None` means the first page.
    pub cursor: Option<String>,
    pub limit: usize,
    /// The user asked to refresh: a source with a cache must ask the server
    /// even if it synced a moment ago.
    pub refresh: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Page<T> {
    pub items: Vec<T>,
    /// Cursor of the following page; `None` at the end of the listing.
    pub next: Option<String>,
}
