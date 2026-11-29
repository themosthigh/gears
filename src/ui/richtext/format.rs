//! Runs the toolbar's `Command`s on the buffer. With a selection a command
//! changes the selected text; without one, character formatting is kept in
//! `Session::pending` and lands on what is typed next.

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::para;
use super::session::{Edit, Pending, Session};
use super::tags::{self, BG, FG, FONT, LINK, MARKER, SIZE};
use crate::compose::command::Command;
use crate::compose::rich::{Layout, List, MAX_INDENT};

/// Whether every character of `start..end` has `tag` (markers and newlines don't count).
fn all_have(buf: &gtk::TextBuffer, start: &gtk::TextIter, end: &gtk::TextIter, tag: &gtk::TextTag) -> bool {
    let marker = buf.tag_table().lookup(MARKER);
    let mut it = *start;
    while it < *end {
        let skip = it.char() == '\n' || marker.as_ref().is_some_and(|m| it.has_tag(m));
        if !skip && !it.has_tag(tag) {
            return false;
        }
        it.forward_char();
    }
    true
}

/// Removes every tag of `prefixes` from the range.
fn strip(buf: &gtk::TextBuffer, start: &gtk::TextIter, end: &gtk::TextIter, prefixes: &[&str]) {
    for t in tags::with_prefix(buf, prefixes) {
        buf.remove_tag(&t, start, end);
    }
}

fn toggle(buf: &gtk::TextBuffer, pending: &mut Pending, name: &str) {
    let Some(tag) = tags::named(buf, name) else { return };

    match buf.selection_bounds() {
        Some((s, e)) if all_have(buf, &s, &e, &tag) => buf.remove_tag(&tag, &s, &e),
        Some((s, e)) => buf.apply_tag(&tag, &s, &e),
        None => {
            let on = super::typing::at_caret(buf, pending).contains(name);
            pending.edits.push(if on { Edit::Off(name.into()) } else { Edit::On(name.into()) });
        }
    }
}

/// Sets the one tag of its kind (colour, font, size), replacing any other.
fn set_one(buf: &gtk::TextBuffer, pending: &mut Pending, prefix: &'static str, name: String) {
    let Some(tag) = tags::named(buf, &name) else { return };

    match buf.selection_bounds() {
        Some((s, e)) => {
            strip(buf, &s, &e, &[prefix]);
            buf.apply_tag(&tag, &s, &e);
        }
        None => {
            pending.edits.push(Edit::Clear(prefix));
            pending.edits.push(Edit::On(name));
        }
    }
}

/// Reshapes every selected line. A line with no characters yet keeps the
/// shape in `pending` until text arrives.
fn reshape(buf: &gtk::TextBuffer, pending: &mut Pending, change: impl Fn(Layout) -> Layout) {
    for line in para::selected_lines(buf) {
        let (layout, align, _) = para::shape_of(buf, line);
        let layout = change(layout);
        if !para::set_shape(buf, line, layout, align) {
            pending.para = Some((layout, align));
        }
    }
}

pub fn apply(buf: &gtk::TextBuffer, session: &Session, cmd: &Command) {
    if !cmd.is_valid() {
        return;
    }

    // NOTE: these change the text, which wakes the buffer's `changed` handler
    // and with it the pending state, so they must not hold it borrowed.
    match cmd {
        Command::Undo => return buf.undo(),
        Command::Redo => return buf.redo(),
        Command::InsertLink { text, url } => return session.quietly(|| insert_link(buf, text, url)),
        _ => {}
    }

    session.quietly(|| run(buf, &mut session.pending.borrow_mut(), cmd));
}

fn run(buf: &gtk::TextBuffer, pending: &mut Pending, cmd: &Command) {
    match cmd {
        Command::Bold => toggle(buf, pending, tags::BOLD),
        Command::Italic => toggle(buf, pending, tags::ITALIC),
        Command::Underline => toggle(buf, pending, tags::UNDERLINE),
        Command::Strike => toggle(buf, pending, tags::STRIKE),
        Command::FontName(n) => set_one(buf, pending, FONT, format!("{FONT}{}", n.trim())),
        Command::FontSize(n) => set_one(buf, pending, SIZE, format!("{SIZE}{n}")),
        Command::ForeColor(c) => set_one(buf, pending, FG, format!("{FG}{}", c.trim())),
        Command::BackColor(c) => set_one(buf, pending, BG, format!("{BG}{}", c.trim())),
        Command::Align(a) => {
            for line in para::selected_lines(buf) {
                let (layout, _, _) = para::shape_of(buf, line);
                if !para::set_shape(buf, line, layout, Some(*a)) {
                    pending.para = Some((layout, Some(*a)));
                }
            }
        }
        Command::OrderedList => list(buf, pending, List::Number),
        Command::UnorderedList => list(buf, pending, List::Bullet),
        Command::Indent => reshape(buf, pending, |l| Layout { indent: (l.indent + 1).min(MAX_INDENT), ..l }),
        Command::Outdent => reshape(buf, pending, |l| Layout { indent: l.indent.saturating_sub(1), ..l }),
        Command::Quote => reshape(buf, pending, |l| Layout { quote: l.quote.max(1), ..l }),
        Command::Unquote => reshape(buf, pending, |l| Layout { quote: 0, ..l }),
        Command::RemoveFormat => {
            if let Some((s, e)) = buf.selection_bounds() {
                strip(buf, &s, &e, &[tags::BOLD, tags::ITALIC, tags::UNDERLINE, tags::STRIKE, FG, BG, FONT, SIZE, LINK]);
            } else {
                pending.edits.clear();
                pending.edits.extend(["bold", "italic", "underline", "strike"].map(|n| Edit::Off(n.into())));
                pending.edits.extend([FG, BG, FONT, SIZE].map(Edit::Clear));
            }
        }
        Command::Link { url } => {
            if let (Some((s, e)), Some(tag)) = (buf.selection_bounds(), tags::named(buf, &format!("{LINK}{}", url.trim()))) {
                strip(buf, &s, &e, &[LINK]);
                buf.apply_tag(&tag, &s, &e);
            }
        }
        Command::Undo | Command::Redo | Command::InsertLink { .. } => {}
    }
}

/// A new link with its own text, replacing the selection if there is one.
fn insert_link(buf: &gtk::TextBuffer, text: &str, url: &str) {
    if let Some(tag) = tags::named(buf, &format!("{LINK}{}", url.trim())) {
        buf.delete_selection(true, true);
        let mut at = buf.iter_at_offset(buf.cursor_position());
        buf.insert_with_tags(&mut at, text.trim(), &[&tag]);
    }
}

/// Toggles a list: lines already in that list leave it, the rest join it.
fn list(buf: &gtk::TextBuffer, pending: &mut Pending, kind: List) {
    let all_in = para::selected_lines(buf).all(|l| para::shape_of(buf, l).0.list == kind);
    let target = if all_in { List::None } else { kind };
    reshape(buf, pending, |l| Layout { list: target, ..l });
}
