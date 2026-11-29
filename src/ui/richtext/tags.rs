//! The text buffer's tags. Character formatting and paragraph shape are both
//! tags, and a tag's *name* is its meaning (`fg:#ff0000`, `para:b:1:0`), so
//! the buffer can be read back into a `Doc` without any side table.

use std::cell::Cell;

use relm4::gtk;
use relm4::gtk::gdk;
use relm4::gtk::pango;
use relm4::gtk::prelude::*;

use crate::compose::command::Align;
use crate::compose::rich::{INDENT_PX, Layout, List, SIZE_PX};

pub const BOLD: &str = "bold";
pub const ITALIC: &str = "italic";
pub const UNDERLINE: &str = "underline";
pub const STRIKE: &str = "strike";
/// The list bullet or number at the start of an item: shown, never sent.
pub const MARKER: &str = "marker";
/// The folded quoted original of a reply.
pub const HIDDEN: &str = "hidden";

pub const FG: &str = "fg:";
pub const BG: &str = "bg:";
pub const FONT: &str = "font:";
pub const SIZE: &str = "size:";
pub const LINK: &str = "link:";
pub const ALIGN: &str = "align:";
pub const PARA: &str = "para:";

/// Width a list item's bullet or number hangs in.
const HANG: i32 = 22;
/// Pixels one quote level moves text right.
const QUOTE_PX: i32 = 16;

thread_local! {
    /// Which link colour new link tags get; see `set_dark`.
    static DARK: Cell<bool> = const { Cell::new(false) };
}

/// Link colours, readable on the light and dark canvas.
fn link_rgba(dark: bool) -> gdk::RGBA {
    let hex = if dark { "#78aeed" } else { "#1a5fb4" };
    gdk::RGBA::parse(hex).unwrap_or(gdk::RGBA::BLUE)
}

/// Follows the app's light or dark look: links already in the buffer and
/// those made later take the matching colour. Everything else is the text
/// view's own theming.
pub fn set_dark(buf: &gtk::TextBuffer, dark: bool) {
    DARK.set(dark);
    for t in with_prefix(buf, &[LINK]) {
        t.set_foreground_rgba(Some(&link_rgba(dark)));
    }
}

/// Creates the tags that never vary. Dynamic ones come from `named`.
pub fn install(buf: &gtk::TextBuffer) {
    let none: &[(&str, &dyn ToValue)] = &[];
    buf.create_tag(Some(BOLD), &[("weight", &700i32)]);
    buf.create_tag(Some(ITALIC), &[("style", &pango::Style::Italic)]);
    buf.create_tag(Some(UNDERLINE), &[("underline", &pango::Underline::Single)]);
    buf.create_tag(Some(STRIKE), &[("strikethrough", &true)]);
    buf.create_tag(Some(MARKER), none);
    buf.create_tag(Some(HIDDEN), &[("invisible", &true)]);

    for (a, j) in [(Align::Left, gtk::Justification::Left), (Align::Center, gtk::Justification::Center), (Align::Right, gtk::Justification::Right), (Align::Justify, gtk::Justification::Fill)] {
        if let Some(t) = buf.create_tag(Some(&align_name(a)), &[("justification", &j)]) {
            // NOTE: paragraph tags sit under character tags, so a colour wins over a quote's grey.
            t.set_priority(0);
        }
    }
}

pub fn align_name(a: Align) -> String {
    let n = match a {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Justify => "justify",
    };
    format!("{ALIGN}{n}")
}

pub fn parse_align(name: &str) -> Option<Align> {
    match name.strip_prefix(ALIGN)? {
        "left" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" => Some(Align::Right),
        "justify" => Some(Align::Justify),
        _ => None,
    }
}

pub fn layout_name(l: Layout) -> String {
    let k = match l.list {
        List::None => 'n',
        List::Bullet => 'b',
        List::Number => 'o',
    };
    format!("{PARA}{k}:{}:{}", l.quote, l.indent)
}

pub fn parse_layout(name: &str) -> Option<Layout> {
    let mut parts = name.strip_prefix(PARA)?.split(':');
    let list = match parts.next()? {
        "n" => List::None,
        "b" => List::Bullet,
        "o" => List::Number,
        _ => return None,
    };
    Some(Layout { list, quote: parts.next()?.parse().ok()?, indent: parts.next()?.parse().ok()? })
}

/// Whether a tag is character formatting (as opposed to paragraph shape).
pub fn is_char(name: &str) -> bool {
    matches!(name, BOLD | ITALIC | UNDERLINE | STRIKE) || [FG, BG, FONT, SIZE, LINK].iter().any(|p| name.starts_with(p))
}

/// The tag called `name`, made on first use. `None` for a name that is not
/// valid (a colour GTK cannot read, a size off the scale).
pub fn named(buf: &gtk::TextBuffer, name: &str) -> Option<gtk::TextTag> {
    let table = buf.tag_table();
    if let Some(t) = table.lookup(name) {
        return Some(t);
    }

    let value = |p: &str| name.strip_prefix(p).map(str::to_string);
    if let Some(v) = value(FG) {
        let c = gdk::RGBA::parse(v).ok()?;
        return buf.create_tag(Some(name), &[("foreground-rgba", &c)]);
    }
    if let Some(v) = value(BG) {
        let c = gdk::RGBA::parse(v).ok()?;
        return buf.create_tag(Some(name), &[("background-rgba", &c)]);
    }
    if let Some(v) = value(FONT) {
        return buf.create_tag(Some(name), &[("family", &v)]);
    }
    if let Some(v) = value(SIZE) {
        let px = SIZE_PX.get(v.parse::<usize>().ok()?.checked_sub(1)?)?;
        return buf.create_tag(Some(name), &[("size-points", &(*px as f64 * 0.75))]);
    }
    if value(LINK).is_some() {
        return buf.create_tag(Some(name), &[("underline", &pango::Underline::Single), ("foreground-rgba", &link_rgba(DARK.get()))]);
    }

    let l = parse_layout(name)?;
    let base = QUOTE_PX * l.quote as i32 + INDENT_PX as i32 * l.indent as i32;
    let tag = if l.list == List::None {
        buf.create_tag(Some(name), &[("left-margin", &base)])?
    } else {
        buf.create_tag(Some(name), &[("left-margin", &(base + HANG)), ("indent", &-HANG)])?
    };
    if l.quote > 0 {
        tag.set_foreground_rgba(Some(&gdk::RGBA::new(0.5, 0.5, 0.5, 1.0)));
    }
    tag.set_priority(0);
    Some(tag)
}

/// Names of the tags at an iterator.
pub fn names_at(it: &gtk::TextIter) -> Vec<String> {
    it.tags().iter().filter_map(|t| t.name()).map(|n| n.to_string()).collect()
}

/// Every tag whose name starts with one of `prefixes`.
pub fn with_prefix(buf: &gtk::TextBuffer, prefixes: &[&str]) -> Vec<gtk::TextTag> {
    let found = std::cell::RefCell::new(vec![]);
    buf.tag_table().foreach(|t| {
        if t.name().is_some_and(|n| prefixes.iter().any(|p| n.starts_with(p))) {
            found.borrow_mut().push(t.clone());
        }
    });
    found.into_inner()
}

#[cfg(test)]
#[path = "tags_tests.rs"]
mod tests;
