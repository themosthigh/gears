//! What the editor page tells the app: its HTML, its height and the state
//! of the block-level formatting at the caret. Parsed strictly; the HTML is
//! still untrusted text and must go through `html_out::sanitize_outgoing`.

use serde::Deserialize;

use super::command::Align;

/// Largest report accepted, so a runaway page cannot flood the app.
const MAX_REPORT_BYTES: usize = 8 * 1024 * 1024;
/// Tallest height believed; past this the editor scrolls inside itself.
pub const MAX_HEIGHT: i32 = 20_000;

/// Formatting at the caret, as the toolbar shows it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Attrs {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub ordered: bool,
    pub unordered: bool,
    pub quote: bool,
    pub align: Option<Align>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct State {
    ol: bool,
    ul: bool,
    left: bool,
    center: bool,
    right: bool,
    quote: bool,
}

#[derive(Debug, Deserialize)]
pub struct Report {
    pub html: String,
    height: f64,
    #[serde(default)]
    state: State,
    /// Whether the person wrote anything outside the quoted original.
    #[serde(default)]
    own: bool,
    /// Whether the quoted original is still in the page.
    #[serde(default)]
    quote: bool,
}

impl Report {
    /// `None` for anything that is not a well-formed report.
    pub fn parse(text: &str) -> Option<Report> {
        if text.len() > MAX_REPORT_BYTES {
            return None;
        }
        serde_json::from_str(text).ok()
    }

    pub fn has_text(&self) -> bool {
        self.own
    }

    pub fn has_quote(&self) -> bool {
        self.quote
    }

    /// The page height in pixels, never negative or absurd.
    pub fn height(&self) -> i32 {
        if self.height.is_finite() { (self.height.ceil() as i32).clamp(0, MAX_HEIGHT) } else { 0 }
    }

    /// Block-level attributes only; character attributes (bold and so on)
    /// come from WebKit's typing attributes, which are exact at the caret.
    // NOTE: the caller merges the two before showing them.
    pub fn block_attrs(&self) -> Attrs {
        let s = &self.state;
        let align = match (s.left, s.center, s.right) {
            (_, true, _) => Some(Align::Center),
            (_, _, true) => Some(Align::Right),
            (true, _, _) => Some(Align::Left),
            _ => None,
        };
        Attrs { ordered: s.ol, unordered: s.ul, quote: s.quote, align, ..Attrs::default() }
    }
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
