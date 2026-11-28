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
    pub body: String,
    /// The whole conversation, oldest first. The last entry is `body`.
    pub thread: Vec<ThreadMessage>,
}

/// One message inside a conversation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThreadMessage {
    pub id: String,
    pub from: String,
    pub from_addr: String,
    pub to: String,
    /// Display date, e.g. "Friday, May 22, 22:31".
    pub date: String,
    /// Plain-text rendition; also the fallback and the snippet source.
    pub body: String,
    /// The raw HTML part when the message has one. NOTE: unsanitized, the
    /// reader must run it through `ui::reader::sanitize` before display.
    // WARN: `default` keeps cache rows written before this field readable.
    #[serde(default)]
    pub html: Option<String>,
    /// Metadata only; bytes are fetched on demand, see `MailSource::attachment`.
    #[serde(default)]
    pub attachments: Vec<Attachment>,
    /// The RFC 5322 Message-ID without angle brackets; what a reply cites in
    /// `In-Reply-To`. Absent on rows saved before replies existed.
    #[serde(default)]
    pub rfc_id: Option<String>,
    /// Ids of the `References` header, oldest first, without angle brackets.
    #[serde(default)]
    pub references: Vec<String>,
    /// Cc addresses, comma separated like `to`.
    #[serde(default)]
    pub cc: String,
    /// Reply-To address when the sender asked for answers elsewhere.
    #[serde(default)]
    pub reply_to: String,
    /// Sent by the active account.
    pub is_me: bool,
}

/// A file part of a message. Inline parts (`inline`) are images the HTML
/// body references through `cid:` and are not shown as chips.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    /// Index of the part within the parsed message; stable for a given raw
    /// message, which is all `MailSource::attachment` needs to find it again.
    pub id: String,
    pub filename: String,
    pub mime: String,
    pub size: u64,
    /// Value of Content-ID without angle brackets, what `cid:` URLs name.
    pub content_id: Option<String>,
    pub inline: bool,
}

impl Attachment {
    /// "12 B", "2 KB" or "3.0 MB", what the chip shows next to the name.
    pub fn size_label(&self) -> String {
        match self.size {
            0..=1023 => format!("{} B", self.size),
            1024..=1_048_575 => format!("{} KB", self.size / 1024),
            _ => format!("{:.1} MB", self.size as f64 / 1_048_576.0),
        }
    }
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
