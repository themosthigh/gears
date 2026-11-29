// DUMMY
//! Pure rules of the reply input: who it answers, what to hint, whether the
//! draft can be sent and how tall the editor may grow.

use crate::compose::line;

/// One row of text, and the tallest the editor grows before it scrolls inside.
pub const MIN_HEIGHT: i32 = 120;
pub const MAX_HEIGHT: i32 = 320;

/// The editor's height for a content height it reported.
pub fn editor_height(reported: i32) -> i32 {
    reported.clamp(MIN_HEIGHT, MAX_HEIGHT)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Reply,
    ReplyAll,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Reply => "Reply",
            Mode::ReplyAll => "Reply all",
        }
    }

    /// Icon of the mode control; follows the choice.
    pub fn icon(self) -> &'static str {
        match self {
            Mode::Reply => crate::ui::icons::message::REPLY,
            Mode::ReplyAll => crate::ui::icons::message::REPLY_ALL,
        }
    }

    /// Who the answer goes to, as the pure recipient rules know it.
    pub fn kind(self) -> crate::mail::ReplyKind {
        match self {
            Mode::Reply => crate::mail::ReplyKind::Reply,
            Mode::ReplyAll => crate::mail::ReplyKind::ReplyAll,
        }
    }
}

pub fn placeholder(mode: Mode, recipient: &str) -> String {
    match mode {
        Mode::ReplyAll => "Reply all\u{2026}".into(),
        Mode::Reply if recipient.is_empty() => "Reply\u{2026}".into(),
        Mode::Reply => format!("Reply to {recipient}\u{2026}"),
    }
}

/// What the reply box needs to know about the message it answers. Built by
/// `send::reply_ctx`; the box never reads the thread itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReplyCtx {
    /// The account's address.
    pub me: String,
    /// Editor starting content: a line to type in, then the quoted original.
    pub draft: String,
    /// (To, Cc) for each mode.
    pub reply: (Vec<String>, Vec<String>),
    pub reply_all: (Vec<String>, Vec<String>),
}

impl ReplyCtx {
    fn pair(&self, mode: Mode) -> &(Vec<String>, Vec<String>) {
        match mode {
            Mode::Reply => &self.reply,
            Mode::ReplyAll => &self.reply_all,
        }
    }

    /// The recipient line a mode starts with.
    pub fn line(&self, mode: Mode) -> String {
        let (to, cc) = self.pair(mode);
        line::show(to, cc)
    }

    pub fn cc(&self, mode: Mode) -> &[String] {
        &self.pair(mode).1
    }
}

/// Why Send is or is not available; the box shows `tip` on the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendState {
    Ready,
    ReadOnly,
    Busy,
    NoText,
    BadRecipients,
    Attachments,
}

impl SendState {
    /// First reason that applies, most fundamental first.
    pub fn of(read_only: bool, busy: bool, has_text: bool, line_ok: bool, attachments: usize) -> Self {
        match () {
            _ if read_only => Self::ReadOnly,
            _ if busy => Self::Busy,
            _ if !line_ok => Self::BadRecipients,
            // NOTE: attachments are listed and kept, but the message path does not carry them yet (M4.5).
            _ if attachments > 0 => Self::Attachments,
            _ if !has_text => Self::NoText,
            _ => Self::Ready,
        }
    }

    pub fn can_send(self) -> bool {
        self == Self::Ready
    }

    pub fn tip(self) -> &'static str {
        match self {
            Self::Ready => "Send (Ctrl+Enter)",
            Self::ReadOnly => crate::ui::components::menu_item::READ_ONLY_TIP,
            Self::Busy => "Sending\u{2026}",
            Self::NoText => "Write something to send",
            Self::BadRecipients => "Fix the recipient addresses first",
            Self::Attachments => "Sending attachments is not available yet; remove them to send",
        }
    }
}

#[cfg(test)]
#[path = "composer_layout_tests.rs"]
mod tests;
