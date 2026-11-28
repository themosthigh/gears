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

#[cfg(test)]
mod tests;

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
    pub const MOVE_TO: &str = "send-to-symbolic";
    pub const ARCHIVE: &str = "folder-download-symbolic";
    pub const DELETE: &str = super::folder::TRASH;
    pub const SPAM: &str = super::status::WARNING;
    pub const SELECT_ALL: &str = "edit-select-all-symbolic";
}

/// Composer controls.
pub mod compose {
    pub const SEND: &str = "go-up-symbolic";
    pub const EXPAND: &str = "view-fullscreen-symbolic";
    pub const COLLAPSE: &str = "view-restore-symbolic";
}

/// Window chrome, headers and generic controls.
pub mod chrome {
    pub const MENU: &str = "open-menu-symbolic";
    pub const MORE: &str = "view-more-symbolic";
    pub const SIDEBAR: &str = "sidebar-show-symbolic";
    pub const REFRESH: &str = "view-refresh-symbolic";
    pub const SEARCH: &str = "system-search-symbolic";
    pub const CLOSE: &str = "window-close-symbolic";
    pub const BACK: &str = "go-previous-symbolic";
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
    message::MOVE_TO,
    message::ARCHIVE,
    message::SELECT_ALL,
    compose::SEND,
    compose::EXPAND,
    compose::COLLAPSE,
    chrome::MENU,
    chrome::MORE,
    chrome::SIDEBAR,
    chrome::REFRESH,
    chrome::SEARCH,
    chrome::CLOSE,
    chrome::BACK,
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
