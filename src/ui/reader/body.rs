// DUMMY
//! Builds the heading and body widgets of one message.

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::quote::{self, Seg};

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

/// One-line preview of a body: the author's first words, quotes skipped.
// NOTE: no longer shown in the header (folded and open rows are the same); kept for a future preview.
#[allow(dead_code)]
pub fn snippet(body: &str) -> String {
    quote::segments(body)
        .into_iter()
        .find_map(|s| match s {
            Seg::Text(t) => Some(t.split_whitespace().collect::<Vec<_>>().join(" ")),
            _ => None,
        })
        .unwrap_or_default()
}

/// The quoted text of a plain-text message behind a "•••" chip that reveals it.
fn folded(text: &str) -> gtk::Box {
    let q = text_label(text);
    q.add_css_class("quote-block");
    let reveal = gtk::Revealer::new();
    reveal.set_child(Some(&q));

    let chip = gtk::ToggleButton::with_label("\u{2022}\u{2022}\u{2022}");
    chip.add_css_class("fold-chip");
    chip.set_halign(gtk::Align::Start);
    chip.set_tooltip_text(Some("Show trimmed content"));
    chip.bind_property("active", &reveal, "reveal-child").sync_create().build();

    let out = gtk::Box::new(gtk::Orientation::Vertical, 4);
    out.append(&chip);
    out.append(&reveal);
    out
}

/// Appends the paragraphs of `body` to `into`; quoted history sits behind a chip.
pub fn append_body(into: &gtk::Box, body: &str) {
    for seg in quote::segments(body) {
        match seg {
            Seg::Text(t) => into.append(&text_label(&t)),
            Seg::Folded(t) => into.append(&folded(&t)),
            Seg::Quote(t) => {
                let q = text_label(&t);
                q.add_css_class("quote-block");
                into.append(&q);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use fake::Fake;
    use fake::faker::lorem::en::Sentence;

    use super::*;

    #[test]
    fn snippet_is_the_first_text_paragraph() {
        let (hi, bye): (String, String) = (Sentence(2..4).fake(), Sentence(2..4).fake());
        assert_eq!(snippet(&format!("> quoted\n\n{hi}\n{bye}")), format!("{hi} {bye}"));
    }

    #[test]
    fn snippet_skips_the_attribution_and_quote() {
        assert_eq!(snippet("On Mon, Nov 3, 2025 at 10:15 AM Ana <a@x.io> wrote:\n> old"), "");
    }
}
