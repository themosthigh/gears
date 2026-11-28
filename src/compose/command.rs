//! The formatting commands the composer toolbar can issue, mapped to WebKit
//! `execCommand` names. Arguments are validated here so a colour, font or
//! link typed by a person (or pasted) can never inject script or markup.

use super::css;
use super::html_out::is_safe_link;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Bold,
    Italic,
    Underline,
    Strike,
    FontName(String),
    /// The legacy 1..=7 scale `execCommand` understands.
    FontSize(u8),
    ForeColor(String),
    BackColor(String),
    Align(Align),
    OrderedList,
    UnorderedList,
    Indent,
    Outdent,
    Quote,
    /// Turns the current block back into a plain paragraph.
    Unquote,
    RemoveFormat,
    Link { url: String },
    /// A new link with its own text, for when nothing is selected.
    InsertLink { text: String, url: String },
    Undo,
    Redo,
}

impl Command {
    /// Whether the argument (if any) passes validation.
    pub fn is_valid(&self) -> bool {
        match self {
            Command::FontName(n) => css::is_font_family(n, false) && !n.contains(','),
            Command::FontSize(s) => (1..=7).contains(s),
            Command::ForeColor(c) | Command::BackColor(c) => css::is_color(c),
            Command::Link { url } => is_safe_link(url),
            Command::InsertLink { text, url } => is_safe_link(url) && !text.trim().is_empty() && text.len() <= 512,
            _ => true,
        }
    }

    /// The `execCommand` name and value. An invalid command gives an empty
    /// name and no value; callers must skip those.
    // WARN: never build the editor call from the enum's fields directly,
    // always go through this so validation is not bypassed.
    pub fn exec(&self) -> (&'static str, Option<String>) {
        if !self.is_valid() {
            return ("", None);
        }

        match self {
            Command::Bold => ("bold", None),
            Command::Italic => ("italic", None),
            Command::Underline => ("underline", None),
            Command::Strike => ("strikeThrough", None),
            Command::FontName(n) => ("fontName", Some(n.trim().to_string())),
            Command::FontSize(s) => ("fontSize", Some(s.to_string())),
            Command::ForeColor(c) => ("foreColor", Some(c.trim().to_string())),
            // NOTE: `hiliteColor` is the one WebKit applies as a background.
            Command::BackColor(c) => ("hiliteColor", Some(c.trim().to_string())),
            Command::Align(Align::Left) => ("justifyLeft", None),
            Command::Align(Align::Center) => ("justifyCenter", None),
            Command::Align(Align::Right) => ("justifyRight", None),
            Command::Align(Align::Justify) => ("justifyFull", None),
            Command::OrderedList => ("insertOrderedList", None),
            Command::UnorderedList => ("insertUnorderedList", None),
            Command::Indent => ("indent", None),
            Command::Outdent => ("outdent", None),
            Command::Quote => ("formatBlock", Some("blockquote".into())),
            Command::Unquote => ("formatBlock", Some("p".into())),
            Command::RemoveFormat => ("removeFormat", None),
            Command::Link { url } => ("createLink", Some(url.trim().to_string())),
            // NOTE: `is_safe_link` forbids quotes and angle brackets, so the
            // URL cannot leave the attribute; the text is escaped here.
            Command::InsertLink { text, url } => {
                ("insertHTML", Some(format!("<a href=\"{}\">{}</a>", url.trim(), escape_text(text.trim()))))
            }
            Command::Undo => ("undo", None),
            Command::Redo => ("redo", None),
        }
    }
}

/// Text made safe to sit between tags.
fn escape_text(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
