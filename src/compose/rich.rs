//! The message body as plain data: paragraphs of styled runs. This is what
//! the native editor (a `GtkTextView`) loads from and saves to HTML, so the
//! text view never has to know about markup, and the markup never has to know
//! about the text view.

use super::command::Align;

/// Pixel sizes of the legacy 1..=7 scale `Command::FontSize` speaks.
pub const SIZE_PX: [u32; 7] = [10, 13, 16, 18, 24, 32, 48];
/// Deepest nesting of quotes and indents kept; deeper input is clamped.
pub const MAX_QUOTE: u8 = 4;
pub const MAX_INDENT: u8 = 6;
/// Width of one indent step, as sent in `margin-left`.
pub const INDENT_PX: u32 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum List {
    #[default]
    None,
    Bullet,
    Number,
}

/// The block-level shape of a paragraph (everything but its alignment).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layout {
    pub list: List,
    /// How many quotes deep, `0` for the writer's own text.
    pub quote: u8,
    pub indent: u8,
}

/// Character formatting; every field maps to one tag in the text view.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Style {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub fg: Option<String>,
    pub bg: Option<String>,
    pub font: Option<String>,
    /// Index into `SIZE_PX` plus one.
    pub size: Option<u8>,
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub style: Style,
}

/// One paragraph: a line of the text view.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Block {
    pub layout: Layout,
    pub align: Option<Align>,
    pub runs: Vec<Run>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Doc {
    pub blocks: Vec<Block>,
}

impl Block {
    pub fn with(layout: Layout, align: Option<Align>) -> Block {
        Block { layout, align, runs: vec![] }
    }

    /// Appends text, joining it to the last run when the style matches.
    pub fn push(&mut self, text: &str, style: &Style) {
        if text.is_empty() {
            return;
        }
        match self.runs.last_mut() {
            Some(last) if last.style == *style => last.text.push_str(text),
            _ => self.runs.push(Run { text: text.to_string(), style: style.clone() }),
        }
    }

    pub fn text(&self) -> String {
        self.runs.iter().map(|r| r.text.as_str()).collect()
    }

    pub fn is_blank(&self) -> bool {
        self.runs.iter().all(|r| r.text.trim().is_empty())
    }
}

impl Doc {
    /// Index of the first paragraph of the quoted original at the end of the
    /// message (a reply's trailing quote), if there is one.
    pub fn trailing_quote_start(&self) -> Option<usize> {
        let tail = self.blocks.iter().rev().take_while(|b| b.layout.quote > 0).count();
        (tail > 0).then(|| self.blocks.len() - tail)
    }

    /// Whether anything was written outside the trailing quoted original.
    pub fn has_own_text(&self) -> bool {
        let end = self.trailing_quote_start().unwrap_or(self.blocks.len());
        self.blocks[..end].iter().any(|b| !b.is_blank())
    }
}

/// The legacy size (1..=7) closest to a pixel size.
pub fn nearest_size(px: f64) -> u8 {
    let best = SIZE_PX.iter().enumerate().min_by(|(_, a), (_, b)| {
        (**a as f64 - px).abs().total_cmp(&(**b as f64 - px).abs())
    });
    best.map_or(3, |(i, _)| i as u8 + 1)
}
