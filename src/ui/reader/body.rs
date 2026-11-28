// DUMMY
//! Builds the heading and body widgets of one message.

use relm4::gtk;
use relm4::gtk::prelude::*;


#[derive(Debug, PartialEq)]
pub enum Block {
    Text(String),
    Quote(String),
}

/// Splits plain text into paragraphs; paragraphs made of `> ` lines are quotes.
pub fn blocks(body: &str) -> Vec<Block> {
    body.split("\n\n")
        .filter(|p| !p.trim().is_empty())
        .map(|p| {
            if p.lines().all(|l| l.starts_with('>')) {
                let text: Vec<&str> = p.lines().map(|l| l.trim_start_matches('>').trim()).collect();
                Block::Quote(text.join("\n"))
            } else {
                Block::Text(p.trim().to_string())
            }
        })
        .collect()
}

pub fn text_label(text: &str) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_wrap(true);
    // NOTE: WordChar lets a URL or token longer than the pane break anywhere;
    // the default (word) makes the longest word the label's minimum width,
    // which pushed the whole window wider.
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    l.set_hexpand(true);
    l.set_xalign(0.0);
    l.set_selectable(true);
    l
}

/// One-line preview of a body: its first text paragraph.
pub fn snippet(body: &str) -> String {
    blocks(body)
        .into_iter()
        .find_map(|b| match b {
            Block::Text(t) => Some(t.replace('\n', " ")),
            Block::Quote(_) => None,
        })
        .unwrap_or_default()
}

/// Appends paragraphs and quote blocks of `body` to `into`.
pub fn append_body(into: &gtk::Box, body: &str) {
    for block in blocks(body) {
        match block {
            Block::Text(t) => into.append(&text_label(&t)),
            Block::Quote(t) => {
                let q = text_label(&t);
                q.add_css_class("quote-block");
                into.append(&q);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippet_is_the_first_text_paragraph() {
        assert_eq!(snippet("> quoted\n\nHello\nthere\n\nBye"), "Hello there");
    }

    #[test]
    fn quotes_are_split_from_text() {
        let b = blocks("Hi\n\n> old line\n> second\n\nBye");
        assert_eq!(
            b,
            vec![
                Block::Text("Hi".into()),
                Block::Quote("old line\nsecond".into()),
                Block::Text("Bye".into()),
            ]
        );
    }
}
