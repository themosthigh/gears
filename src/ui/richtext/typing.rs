//! Typing: what a newly typed character looks like, and what the toolbar
//! should show at the caret. A text view gives new text no formatting of its
//! own, so the style of the character before the caret is carried over here.

use std::collections::HashSet;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::para;
use super::session::{Pending, Session};
use super::tags;
use crate::compose::report::Attrs;
use crate::compose::rich::List;

// NOTE: a link does not grow when typing continues after it, and the start of
// a line has nothing to carry.
/// Character tags in effect at the caret: those of the character before it,
/// with the formatting chosen since applied on top.
pub fn at_caret(buf: &gtk::TextBuffer, pending: &Pending) -> HashSet<String> {
    at_offset(buf, buf.cursor_position(), pending)
}

/// Records where the user's text went, so `on_changed` can style it. The
/// editor's own edits (`busy`) are not typing.
pub fn on_insert(session: &Session, at: i32, text: &str) {
    if !session.busy.get() {
        session.inserted.set(Some((at, text.chars().count() as i32)));
    }
}

/// Styles what was just inserted: character formatting from the caret's
/// style, and the paragraph shape for lines that arrived without one.
pub fn style_inserted(buf: &gtk::TextBuffer, session: &Session) {
    let Some((at, len)) = session.inserted.take() else { return };
    let (start, end) = (buf.iter_at_offset(at), buf.iter_at_offset(at + len));

    let want = at_offset(buf, at, &session.pending.borrow());
    for name in want.iter().filter_map(|n| tags::named(buf, n)) {
        buf.apply_tag(&name, &start, &end);
    }
    let off: Vec<_> = tags::with_prefix(buf, &[tags::BOLD, tags::ITALIC, tags::UNDERLINE, tags::STRIKE, tags::FG, tags::BG, tags::FONT, tags::SIZE])
        .into_iter()
        .filter(|t| t.name().is_some_and(|n| !want.contains(n.as_str())))
        .collect();
    for t in off {
        buf.remove_tag(&t, &start, &end);
    }

    let mut pending = session.pending.borrow_mut();
    for line in start.line()..=end.line() {
        let (_, _, tagged) = para::shape_of(buf, line);
        if tagged {
            continue;
        }
        let from = pending.para.take().or_else(|| (line > 0).then(|| para::shape_of(buf, line - 1)).filter(|s| s.2).map(|s| (s.0, s.1)));
        if let Some((layout, align)) = from
            && !para::set_shape(buf, line, layout, align)
        {
            pending.para = Some((layout, align));
        }
    }
    pending.edits.clear();
}

/// `at_caret` for any position, with its explanation.
fn at_offset(buf: &gtk::TextBuffer, at: i32, pending: &Pending) -> HashSet<String> {
    let mut it = buf.iter_at_offset(at);
    let mut base = HashSet::new();
    if !it.starts_line() && it.backward_char() {
        base.extend(tags::names_at(&it).into_iter().filter(|n| tags::is_char(n) && !n.starts_with(tags::LINK)));
    }
    pending.resolve(base)
}

/// Formatting at the caret, as the toolbar shows it.
pub fn attrs(buf: &gtk::TextBuffer, session: &Session) -> Attrs {
    let chars = at_caret(buf, &session.pending.borrow());
    let line = buf.iter_at_offset(buf.cursor_position()).line();
    let (layout, align, _) = para::shape_of(buf, line);

    Attrs {
        bold: chars.contains(tags::BOLD),
        italic: chars.contains(tags::ITALIC),
        underline: chars.contains(tags::UNDERLINE),
        strike: chars.contains(tags::STRIKE),
        ordered: layout.list == List::Number,
        unordered: layout.list == List::Bullet,
        quote: layout.quote > 0,
        align,
    }
}

/// Keeps the caret out of a list marker: it belongs to the item, not the text.
pub fn clamp_to_text(buf: &gtk::TextBuffer) {
    let at = buf.iter_at_offset(buf.cursor_position());
    let len = para::marker_len(buf, at.line());
    if len > 0 && at.line_offset() < len && buf.selection_bounds().is_none() {
        let mut to = buf.iter_at_line(at.line()).unwrap_or(at);
        to.forward_chars(len);
        buf.place_cursor(&to);
    }
}
