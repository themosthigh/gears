// DUMMY
//! The conversation as stacked cards, plus the pure rules behind it.

use relm4::gtk;
use relm4::gtk::prelude::*;

use std::rc::Rc;

use super::card;
use super::ctx::Ctx;
use crate::mail::{Message, ThreadMessage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vis {
    /// Folded into the "Show N earlier messages" row.
    Hidden,
    Collapsed,
    Expanded,
}

/// Gmail's layout: the newest message is open, older ones are one line, and
/// from four messages on everything between the first and the last two hides.
pub fn plan(n: usize) -> Vec<Vis> {
    let mut v = vec![Vis::Collapsed; n];
    if let Some(last) = v.last_mut() {
        *last = Vis::Expanded;
    }
    if n >= 4 {
        v[1..n - 2].fill(Vis::Hidden);
    }
    v
}

/// Adds a sent message at the end, unless it is already there.
pub fn append(thread: &mut Vec<ThreadMessage>, m: ThreadMessage) -> bool {
    if thread.iter().any(|t| t.id == m.id) {
        return false;
    }
    thread.push(m);
    true
}

/// Replaces the children of `into` with the cards of `m`'s thread and sets the
/// subject, which is shown once above them.
pub fn render(subject: &gtk::Label, into: &gtk::Box, m: &Message, ctx: &Rc<Ctx>) {
    while let Some(c) = into.first_child() {
        into.remove(&c);
    }
    subject.set_label(&m.summary.subject);

    let vis = plan(m.thread.len());
    let cards: Vec<gtk::Box> = m.thread.iter().zip(&vis).map(|(tm, v)| card::build(tm, *v, ctx)).collect();
    let hidden: Vec<gtk::Box> =
        cards.iter().zip(&vis).filter(|(_, v)| **v == Vis::Hidden).map(|(c, _)| c.clone()).collect();

    for (i, c) in cards.iter().enumerate() {
        into.append(c);
        // The row sits right after the first card, before the folded ones.
        if i == 0 && !hidden.is_empty() {
            into.append(&earlier_row(hidden.clone()));
        }
    }
}

/// EarlierMessagesRow: reveals the folded cards once, then goes away.
fn earlier_row(hidden: Vec<gtk::Box>) -> gtk::Button {
    let b = gtk::Button::with_label(&format!("Show {} earlier messages", hidden.len()));
    b.add_css_class("flat");
    b.connect_clicked(move |b| {
        b.set_visible(false);
        hidden.iter().for_each(|c| c.set_visible(true));
    });
    b
}

/// A just-sent message: appended expanded, below the others.
pub fn append_card(into: &gtk::Box, m: &ThreadMessage, ctx: &Rc<Ctx>) {
    into.append(&card::build(m, Vis::Expanded, ctx));
}

#[cfg(test)]
mod tests {
    use super::*;
    use Vis::*;

    fn msg(id: &str) -> ThreadMessage {
        ThreadMessage {
            id: id.into(),
            from: String::new(),
            from_addr: String::new(),
            to: String::new(),
            date: String::new(),
            body: String::new(),
            is_me: true,
            ..Default::default()
        }
    }

    #[test]
    fn short_threads_show_every_card() {
        assert_eq!(plan(1), [Expanded]);
        assert_eq!(plan(2), [Collapsed, Expanded]);
        assert_eq!(plan(3), [Collapsed, Collapsed, Expanded]);
    }

    #[test]
    fn long_threads_fold_the_middle() {
        assert_eq!(plan(4), [Collapsed, Hidden, Collapsed, Expanded]);
        let p = plan(8);
        assert_eq!(p.iter().filter(|v| **v == Hidden).count(), 5);
        assert_eq!((p[0], p[6], p[7]), (Collapsed, Collapsed, Expanded));
    }

    #[test]
    fn sending_appends_in_order_once() {
        let mut t = vec![msg("a")];
        assert!(append(&mut t, msg("b")));
        assert!(!append(&mut t, msg("b")));
        assert_eq!(t.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }
}
