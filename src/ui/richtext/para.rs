//! Paragraph operations. A paragraph is a line of the buffer, and its shape
//! (list, quote depth, indent, alignment) is carried by tags on all of the
//! line's characters, newline included.

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::tags::{self, ALIGN, MARKER, PARA};
use crate::compose::command::Align;
use crate::compose::rich::{Layout, List};

/// Start of `line` and the start of the next (the buffer end for the last).
pub fn line_range(buf: &gtk::TextBuffer, line: i32) -> Option<(gtk::TextIter, gtk::TextIter)> {
    let start = buf.iter_at_line(line)?;
    let mut end = start;
    if !end.forward_line() {
        end = buf.end_iter();
    }
    Some((start, end))
}

/// The end of the text on the line `at` is on (before its newline).
// NOTE: `forward_to_line_end` on an empty line would skip to the next one.
pub fn text_end(at: &gtk::TextIter) -> gtk::TextIter {
    let mut end = *at;
    if !end.ends_line() {
        end.forward_to_line_end();
    }
    end
}

/// Shape of `line`, and whether its tags were found (an empty last line has none).
pub fn shape_of(buf: &gtk::TextBuffer, line: i32) -> (Layout, Option<Align>, bool) {
    let Some(start) = buf.iter_at_line(line) else { return (Layout::default(), None, false) };
    let names = tags::names_at(&start);

    let layout = names.iter().find_map(|n| tags::parse_layout(n));
    let align = names.iter().find_map(|n| tags::parse_align(n));
    (layout.unwrap_or_default(), align, layout.is_some())
}

/// Gives `line` a shape. `false` when the line has no character yet to carry it.
// NOTE: a list item on an empty line gets its marker right away; that is the
// character that carries the shape (callers run this as an editor edit, not typing).
pub fn set_shape(buf: &gtk::TextBuffer, line: i32, layout: Layout, align: Option<Align>) -> bool {
    let Some((start, end)) = line_range(buf, line) else { return false };
    if start == end {
        if layout.list == List::None {
            return false;
        }
        let mut at = start;
        let found: Vec<_> = [MARKER.to_string(), tags::layout_name(layout)].iter().filter_map(|n| tags::named(buf, n)).collect();
        buf.insert_with_tags(&mut at, "\u{2022} ", &found.iter().collect::<Vec<_>>());
        return set_shape(buf, line, layout, align);
    }

    for t in tags::with_prefix(buf, &[PARA, ALIGN]) {
        buf.remove_tag(&t, &start, &end);
    }
    if let Some(t) = tags::named(buf, &tags::layout_name(layout)) {
        buf.apply_tag(&t, &start, &end);
    }
    if let Some(t) = align.and_then(|a| tags::named(buf, &tags::align_name(a))) {
        buf.apply_tag(&t, &start, &end);
    }
    true
}

/// The lines the caret or selection touches. A selection that ends at the
/// very start of a line does not include that line.
pub fn selected_lines(buf: &gtk::TextBuffer) -> std::ops::RangeInclusive<i32> {
    match buf.selection_bounds() {
        Some((s, e)) => {
            let last = if e.starts_line() && e.line() > s.line() { e.line() - 1 } else { e.line() };
            s.line()..=last
        }
        None => {
            let l = buf.iter_at_offset(buf.cursor_position()).line();
            l..=l
        }
    }
}

/// Characters of list marker at the start of `line`.
pub fn marker_len(buf: &gtk::TextBuffer, line: i32) -> i32 {
    let Some(marker) = buf.tag_table().lookup(MARKER) else { return 0 };
    let Some(start) = buf.iter_at_line(line) else { return 0 };
    if !start.has_tag(&marker) {
        return 0;
    }
    let mut end = start;
    end.forward_to_tag_toggle(Some(&marker));
    end.offset() - start.offset()
}

/// Text of the line without its marker or newline.
pub fn body_text(buf: &gtk::TextBuffer, line: i32) -> String {
    let Some(mut start) = buf.iter_at_line(line) else { return String::new() };
    let end = text_end(&start);
    start.forward_chars(marker_len(buf, line));
    buf.text(&start, &end, true).to_string()
}

/// Makes every list line carry exactly the marker its shape asks for:
/// a bullet, or a number counted among the items around it.
pub fn normalize(buf: &gtk::TextBuffer) {
    let mut count = [0u32; 8];

    for line in 0..buf.line_count() {
        let (layout, align, _) = shape_of(buf, line);
        let depth = (layout.indent as usize).min(7);

        let want = match layout.list {
            List::None => {
                count = [0; 8];
                String::new()
            }
            List::Bullet => {
                count[depth..].fill(0);
                "\u{2022} ".to_string()
            }
            List::Number => {
                count[depth] += 1;
                count[depth + 1..].fill(0);
                format!("{}. ", count[depth])
            }
        };

        let have = marker_len(buf, line);
        let Some(mut start) = buf.iter_at_line(line) else { continue };
        if have > 0 {
            let mut end = start;
            end.forward_chars(have);
            if buf.text(&start, &end, true) == want {
                continue;
            }
            buf.delete(&mut start, &mut end);
        }
        if !want.is_empty() {
            let mut at = start;
            let names: Vec<_> = [MARKER.to_string(), tags::layout_name(layout)].into_iter().chain(align.map(tags::align_name)).collect();
            let found: Vec<_> = names.iter().filter_map(|n| tags::named(buf, n)).collect();
            buf.insert_with_tags(&mut at, &want, &found.iter().collect::<Vec<_>>());
        }
    }
}
