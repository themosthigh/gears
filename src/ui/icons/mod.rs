//! Single source of truth for every icon name the app asks the icon theme for.
//!
//! NOTE: only reference icons through these constants; the `tests` module
//! checks that each one resolves in the installed Adwaita theme, so a typo or
//! a name Adwaita does not ship fails `cargo test` instead of rendering as a
//! blank "missing image" glyph at runtime.
//!
//! WARN: Adwaita has no `mail-inbox-symbolic` or `tag-symbolic`; those used to
//! be referenced here and silently drew nothing. Do not reintroduce them
//! without bundling the artwork.

mod search_path;
#[cfg(test)]
mod tests;

pub use search_path::register as register_search_path;

/// Mail folders shown in the sidebar and stored in the local cache.
pub mod folder {
    pub const ALL_MAIL: &str = super::message::UNREAD;
    pub const INBOX: &str = "mail-send-receive-symbolic";
    pub const TODAY: &str = "document-open-recent-symbolic";
    pub const STARRED: &str = super::message::STARRED;
    pub const SENT: &str = "mail-send-symbolic";
    pub const DRAFTS: &str = "document-edit-symbolic";
    pub const ARCHIVE: &str = "folder-symbolic";
    pub const SPAM: &str = super::status::WARNING;
    pub const TRASH: &str = "user-trash-symbolic";
    pub const IMPORTANT: &str = "emblem-important-symbolic";

    /// Fallback for user labels and unknown folders.
    pub const LABEL: &str = "folder-open-symbolic";
}

/// Per-message state and actions (list rows, reader, toolbars, menus).
pub mod message {
    pub const UNREAD: &str = "mail-unread-symbolic";
    pub const READ: &str = "mail-read-symbolic";
    pub const STARRED: &str = "starred-symbolic";
    pub const UNSTARRED: &str = "non-starred-symbolic";
    pub const REPLY: &str = "mail-reply-sender-symbolic";
    pub const REPLY_ALL: &str = "mail-reply-all-symbolic";
    pub const MOVE_TO: &str = "send-to-symbolic";
    pub const ARCHIVE: &str = "folder-download-symbolic";
    pub const DELETE: &str = super::folder::TRASH;
    pub const SPAM: &str = super::status::WARNING;
    pub const SELECT_ALL: &str = "edit-select-all-symbolic";
}

/// Composer controls.
pub mod compose {
    /// Same glyph as the Sent folder.
    pub const SEND: &str = super::folder::SENT;
    pub const EXPAND: &str = "view-fullscreen-symbolic";
    pub const COLLAPSE: &str = "view-restore-symbolic";

    // Format bar. NOTE: Adwaita ships no quote glyph; QUOTE borrows the
    // closest one until artwork is bundled.
    pub const UNDO: &str = "edit-undo-symbolic";
    pub const REDO: &str = "edit-redo-symbolic";
    pub const BOLD: &str = "format-text-bold-symbolic";
    pub const ITALIC: &str = "format-text-italic-symbolic";
    pub const UNDERLINE: &str = "format-text-underline-symbolic";
    pub const STRIKE: &str = "format-text-strikethrough-symbolic";
    pub const ALIGN_LEFT: &str = "format-justify-left-symbolic";
    pub const ALIGN_CENTER: &str = "format-justify-center-symbolic";
    pub const ALIGN_RIGHT: &str = "format-justify-right-symbolic";
    pub const NUMBERED: &str = "view-list-ordered-symbolic";
    pub const BULLETED: &str = "view-list-bullet-symbolic";
    pub const INDENT: &str = "format-indent-more-symbolic";
    pub const OUTDENT: &str = "format-indent-less-symbolic";
    pub const QUOTE: &str = "insert-text-symbolic";
    pub const CLEAR_FORMAT: &str = "edit-clear-all-symbolic";
    pub const LINK: &str = "insert-link-symbolic";
    pub const COLOUR: &str = "color-select-symbolic";
    pub const ATTACH: &str = "mail-attachment-symbolic";
    pub const DISCARD: &str = super::folder::TRASH;
    /// The sidebar's Compose button; the pencil of the Drafts folder.
    pub const COMPOSE: &str = super::folder::DRAFTS;
}

/// Window chrome, headers and generic controls.
pub mod chrome {
    pub const MENU: &str = "open-menu-symbolic";
    pub const MORE: &str = "view-more-symbolic";
    pub const SIDEBAR: &str = "sidebar-show-symbolic";
    pub const REFRESH: &str = "view-refresh-symbolic";
    pub const SEARCH: &str = "system-search-symbolic";
    pub const CLOSE: &str = "window-close-symbolic";
    pub const CHEVRON_OPEN: &str = "pan-down-symbolic";
    pub const CHEVRON_CLOSED: &str = "pan-end-symbolic";
}

/// Accounts, sign-in and the about dialog.
pub mod account {
    pub const ACCOUNTS: &str = "system-users-symbolic";
    pub const ADD: &str = "list-add-symbolic";
    pub const ACTIVE: &str = "object-select-symbolic";
    pub const REMOVE: &str = super::folder::TRASH;
    pub const APP: &str = super::folder::SENT;
}

/// Attachment chips, by kind of file.
pub mod attachment {
    pub const SAVE: &str = "document-save-symbolic";
    pub const IMAGE: &str = "image-x-generic-symbolic";
    pub const AUDIO: &str = "audio-x-generic-symbolic";
    pub const VIDEO: &str = "video-x-generic-symbolic";
    pub const ARCHIVE: &str = "package-x-generic-symbolic";
    pub const DOCUMENT: &str = "x-office-document-symbolic";
    /// Anything else.
    pub const FILE: &str = "text-x-generic-symbolic";
}

/// Status pages and banners.
pub mod status {
    pub const ERROR: &str = "dialog-error-symbolic";
    pub const WARNING: &str = "dialog-warning-symbolic";
}

/// Every distinct icon name above, so tests can check them in bulk.
///
/// NOTE: aliases (e.g. `folder::SPAM`) are deliberately not repeated here.
#[cfg(test)]
pub const ALL: &[&str] = &[
    folder::INBOX,
    folder::TODAY,
    folder::SENT,
    folder::DRAFTS,
    folder::ARCHIVE,
    folder::TRASH,
    folder::IMPORTANT,
    folder::LABEL,
    message::UNREAD,
    message::READ,
    message::STARRED,
    message::UNSTARRED,
    message::REPLY,
    message::REPLY_ALL,
    message::MOVE_TO,
    message::ARCHIVE,
    message::SELECT_ALL,
    compose::EXPAND,
    compose::COLLAPSE,
    compose::UNDO,
    compose::REDO,
    compose::BOLD,
    compose::ITALIC,
    compose::UNDERLINE,
    compose::STRIKE,
    compose::ALIGN_LEFT,
    compose::ALIGN_CENTER,
    compose::ALIGN_RIGHT,
    compose::NUMBERED,
    compose::BULLETED,
    compose::INDENT,
    compose::OUTDENT,
    compose::QUOTE,
    compose::CLEAR_FORMAT,
    compose::LINK,
    compose::COLOUR,
    compose::ATTACH,
    chrome::MENU,
    chrome::MORE,
    chrome::SIDEBAR,
    chrome::REFRESH,
    chrome::SEARCH,
    chrome::CLOSE,
    chrome::CHEVRON_OPEN,
    chrome::CHEVRON_CLOSED,
    account::ACCOUNTS,
    account::ADD,
    account::ACTIVE,
    attachment::SAVE,
    attachment::IMAGE,
    attachment::AUDIO,
    attachment::VIDEO,
    attachment::ARCHIVE,
    attachment::DOCUMENT,
    attachment::FILE,
    status::ERROR,
    status::WARNING,
];
