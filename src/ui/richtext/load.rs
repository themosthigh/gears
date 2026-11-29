//! `Doc` into the buffer, and back.

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::para;
use super::tags::{self, BG, BOLD, FG, FONT, ITALIC, LINK, MARKER, SIZE, STRIKE, UNDERLINE};
use crate::compose::rich::{Block, Doc, Style};

/// Tag names a style asks for, in the order they are applied.
fn style_tags(s: &Style) -> Vec<String> {
    let mut t = vec![];
    for (on, name) in [(s.bold, BOLD), (s.italic, ITALIC), (s.underline, UNDERLINE), (s.strike, STRIKE)] {
        if on {
            t.push(name.to_string());
        }
    }
    for (prefix, v) in [(FG, s.fg.clone()), (BG, s.bg.clone()), (FONT, s.font.clone()), (SIZE, s.size.map(|n| n.to_string())), (LINK, s.link.clone())] {
        if let Some(v) = v {
            t.push(format!("{prefix}{v}"));
        }
    }
    t
}

/// Replaces the buffer's content. List markers are left to `para::normalize`.
pub fn load(buf: &gtk::TextBuffer, doc: &Doc) {
    buf.set_text("");
    let last = doc.blocks.len().saturating_sub(1);

    for (i, block) in doc.blocks.iter().enumerate() {
        let mut at = buf.end_iter();
        for run in &block.runs {
            let found: Vec<_> = style_tags(&run.style).iter().filter_map(|n| tags::named(buf, n)).collect();
            buf.insert_with_tags(&mut at, &run.text, &found.iter().collect::<Vec<_>>());
        }
        if i < last {
            buf.insert(&mut at, "\n");
        }
        para::set_shape(buf, i as i32, block.layout, block.align);
    }
}

fn style_of(names: &[String]) -> Style {
    let mut s = Style::default();
    for n in names {
        match n.as_str() {
            BOLD => s.bold = true,
            ITALIC => s.italic = true,
            UNDERLINE => s.underline = true,
            STRIKE => s.strike = true,
            _ => {
                let rest = |p: &str| n.strip_prefix(p).map(str::to_string);
                s.fg = rest(FG).or(s.fg.take());
                s.bg = rest(BG).or(s.bg.take());
                s.font = rest(FONT).or(s.font.take());
                s.size = rest(SIZE).and_then(|v| v.parse().ok()).or(s.size);
                s.link = rest(LINK).or(s.link.take());
            }
        }
    }
    s
}

fn block_of(buf: &gtk::TextBuffer, line: i32) -> Block {
    let (layout, align, _) = para::shape_of(buf, line);
    let mut block = Block::with(layout, align);

    let Some(mut at) = buf.iter_at_line(line) else { return block };
    let end = para::text_end(&at);

    while at < end {
        let mut next = at;
        if !next.forward_to_tag_toggle(None::<&gtk::TextTag>) || next > end {
            next = end;
        }
        let names = tags::names_at(&at);
        if !names.iter().any(|n| n == MARKER) {
            block.push(&buf.text(&at, &next, true), &style_of(&names));
        }
        at = next;
    }
    block
}

/// The buffer as a `Doc`: one block per line, markers left out.
pub fn dump(buf: &gtk::TextBuffer) -> Doc {
    Doc { blocks: (0..buf.line_count()).map(|l| block_of(buf, l)).collect() }
}
