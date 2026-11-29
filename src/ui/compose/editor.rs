//! The message body editor as the rest of the app sees it: one component,
//! one set of messages, whatever draws the text. Linux edits in a WebKitGTK
//! view (`editor_webkit`); every other platform has no WebKitGTK, so it edits
//! in a `GtkTextView` (`editor_native`). Both take the same `In`, send the
//! same `Out` and speak sanitized HTML, so parents never know which one runs.

use crate::compose::command::Command;
use crate::compose::report::Attrs;

#[cfg(target_os = "linux")]
pub use super::editor_webkit::Editor;
#[cfg(not(target_os = "linux"))]
pub use super::editor_native::Editor;

pub struct Init {
    /// Starting body; sanitized before it is shown.
    pub html: String,
    pub dark: bool,
    /// Shown while nothing is written.
    pub placeholder: String,
    /// Start with the trailing quoted original hidden (it is still sent).
    pub fold_quote: bool,
}

#[derive(Debug)]
pub enum In {
    Exec(Command),
    SetHtml(String),
    Focus,
    SetDark(bool),
    /// Shows or hides the trailing quoted original inside the page.
    ShowQuote(bool),
    /// Types text at the caret (what was typed before the editor existed).
    InsertText(String),
    // NOTE: the two below are fed by the view's own signals, not by parents.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Report(String),
    Typing,
    /// Reads the page's state right now (no debounce) and answers `Out::Flushed`.
    Flush,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Flushed,
    /// The text view changed (or was resized); only the native editor sends it.
    Edited,
}

#[derive(Debug)]
pub enum Out {
    /// Sanitized HTML, sent only when it changed.
    HtmlChanged(String),
    AttrsChanged(Attrs),
    HeightChanged(i32),
    /// Whether anything was written outside the quoted original.
    TextChanged(bool),
    /// Whether the quoted original is still there (it can be deleted).
    QuoteChanged(bool),
    /// The first report arrived: the page is loaded and takes input.
    Ready,
    /// The state is current; see `In::Flush`.
    Flushed,
}
