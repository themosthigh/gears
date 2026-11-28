// DUMMY
//! The conversation as stacked, folded cards, plus the pure rules behind it.

use relm4::gtk;
use relm4::gtk::prelude::*;

use std::rc::Rc;

use super::card;
use super::ctx::Ctx;
use crate::mail::{Message, ThreadMessage};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vis {
    Collapsed,
    Expanded,
}

/// Every message starts folded to one line and opens on a click, so a long
/// thread costs no web views until the reader asks for one.
pub fn plan(n: usize) -> Vec<Vis> {
    vec![Vis::Collapsed; n]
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

    for (tm, v) in m.thread.iter().zip(plan(m.thread.len())) {
        into.append(&card::build(tm, v, ctx));
    }
}

/// A just-sent message: appended folded like the others, below them.
pub fn append_card(into: &gtk::Box, m: &ThreadMessage, ctx: &Rc<Ctx>) {
    into.append(&card::build(m, Vis::Collapsed, ctx));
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
    fn nothing_opens_by_itself() {
        assert!(plan(0).is_empty());
        for n in [1, 2, 3, 4, 40] {
            assert_eq!(plan(n), vec![Collapsed; n]);
        }
    }

    #[test]
    fn sending_appends_in_order_once() {
        let mut t = vec![msg("a")];
        assert!(append(&mut t, msg("b")));
        assert!(!append(&mut t, msg("b")));
        assert_eq!(t.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }
}
