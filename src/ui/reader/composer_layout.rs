// DUMMY
//! Pure rules of the reply input: which layout to use and what to hint.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// One row: attach, text, mode, send.
    Single,
    /// Text on top, controls underneath.
    Multi,
}

/// Visible text that still fits the single row (and so may switch back).
const SINGLE_FITS: usize = 24;

/// An empty (or blank) draft cannot be sent.
pub fn sendable(text: &str) -> bool {
    !text.trim().is_empty()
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

    /// Who the answer goes to, as the pure recipient rules know it.
    pub fn kind(self) -> crate::mail::ReplyKind {
        match self {
            Mode::Reply => crate::mail::ReplyKind::Reply,
            Mode::ReplyAll => crate::mail::ReplyKind::ReplyAll,
        }
    }
}

/// `lines` is the number of visual lines (wrapping included).
// NOTE: leaving Multi needs a short, single-line text. The text view is
// narrower in the single row, so switching back at any one-line width would
// re-wrap it and flip the layout back and forth.
pub fn next_layout(current: Layout, lines: usize, chars: usize) -> Layout {
    match current {
        Layout::Single if lines > 1 => Layout::Multi,
        Layout::Multi if lines <= 1 && chars < SINGLE_FITS => Layout::Single,
        other => other,
    }
}

pub fn placeholder(mode: Mode, recipient: &str) -> String {
    match mode {
        Mode::ReplyAll => "Reply all\u{2026}".into(),
        Mode::Reply if recipient.is_empty() => "Reply\u{2026}".into(),
        Mode::Reply => format!("Reply to {recipient}\u{2026}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grows_when_the_text_wraps_or_breaks() {
        assert_eq!(next_layout(Layout::Single, 1, 10), Layout::Single);
        assert_eq!(next_layout(Layout::Single, 2, 10), Layout::Multi);
    }

    #[test]
    fn shrinks_only_for_short_single_lines() {
        assert_eq!(next_layout(Layout::Multi, 3, 80), Layout::Multi);
        assert_eq!(next_layout(Layout::Multi, 1, 60), Layout::Multi);
        assert_eq!(next_layout(Layout::Multi, 1, 5), Layout::Single);
        assert_eq!(next_layout(Layout::Multi, 1, 0), Layout::Single);
    }

    #[test]
    fn hints_follow_mode_and_recipient() {
        assert_eq!(placeholder(Mode::Reply, "Ana Silva"), "Reply to Ana Silva\u{2026}");
        assert_eq!(placeholder(Mode::Reply, ""), "Reply\u{2026}");
        assert_eq!(placeholder(Mode::ReplyAll, "Ana"), "Reply all\u{2026}");
    }

    #[test]
    fn blank_drafts_are_not_sendable() {
        assert!(!sendable(""));
        assert!(!sendable(" \n\t"));
        assert!(sendable(" hi "));
    }
}
