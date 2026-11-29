//! The conversation as stacked, folded cards, plus the pure rules behind it.

use std::collections::HashMap;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::ctx::Ctx;
use super::card;
use sticky::Pins;
use crate::mail::{Message, ThreadMessage};

// NOTE: declared here, not in `reader/mod.rs` (over its size budget).
#[path = "sticky.rs"]
pub(super) mod sticky;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vis {
    Collapsed,
    Expanded,
}

/// What each message shows. `prior` is what the reader left it as, when that is
/// known (`None` for a message not seen before). Anything unknown is folded,
/// except the latest, which opens: it is what the reader came for, and the
/// older ones cost no web view until asked for.
pub fn plan(prior: &[Option<Vis>]) -> Vec<Vis> {
    let last = prior.len().saturating_sub(1);

    prior
        .iter()
        .enumerate()
        .map(|(i, p)| p.unwrap_or(if i == last { Vis::Expanded } else { Vis::Collapsed }))
        .collect()
}

/// Adds a sent message at the end, unless it is already there.
pub fn append(thread: &mut Vec<ThreadMessage>, m: ThreadMessage) -> bool {
    if thread.iter().any(|t| t.id == m.id) {
        return false;
    }
    thread.push(m);
    true
}

/// The state of every card now in `from`, by message id.
fn left_by_reader(from: &gtk::Box) -> HashMap<String, Vis> {
    let mut out = HashMap::new();
    let mut c = from.first_child();
    while let Some(w) = c {
        let vis = if w.has_css_class("collapsed") { Vis::Collapsed } else { Vis::Expanded };
        out.insert(w.widget_name().to_string(), vis);
        c = w.next_sibling();
    }
    out
}

/// Replaces the children of `into` with the cards of `m`'s thread and sets the
/// subject, which is shown once above them. With `keep`, a message that is
/// already on screen keeps the state the reader gave it (a refresh or a new
/// arrival must not fold what they are reading); otherwise the thread is new.
pub fn render(subject: &gtk::Label, into: &gtk::Box, m: &Message, ctx: &Rc<Ctx>, pins: &Pins, keep: bool) {
    let seen = if keep { left_by_reader(into) } else { HashMap::new() };
    let prior: Vec<Option<Vis>> = m.thread.iter().map(|t| seen.get(&t.id).copied()).collect();

    while let Some(c) = into.first_child() {
        into.remove(&c);
    }
    pins.clear();
    subject.set_label(&m.summary.subject);

    for (tm, v) in m.thread.iter().zip(plan(&prior)) {
        let (root, pin) = card::build(tm, v, ctx);
        into.append(&root);
        pins.add(pin);
    }
}

/// A just-sent message: it becomes the latest, so it opens like one, below the others.
pub fn append_card(into: &gtk::Box, m: &ThreadMessage, ctx: &Rc<Ctx>, pins: &Pins) {
    let (root, pin) = card::build(m, Vis::Expanded, ctx);
    into.append(&root);
    pins.add(pin);
}

#[cfg(test)]
#[path = "thread_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "gui_probe_thread_tests.rs"]
mod gui_probe_thread;
