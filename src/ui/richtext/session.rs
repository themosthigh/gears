//! What the text view cannot hold itself: formatting chosen with nothing
//! selected (it applies to the next typed character), the paragraph shape of
//! a line with no text yet, and the guard that keeps our own edits from being
//! treated as typing.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use crate::compose::command::Align;
use crate::compose::rich::Layout;

/// One change to the typing style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    On(String),
    Off(String),
    /// Drops every tag starting with the prefix (a new colour replaces the old).
    Clear(&'static str),
}

#[derive(Debug, Default)]
pub struct Pending {
    pub edits: Vec<Edit>,
    /// Shape for the next line of text, when the line has no character to carry a tag.
    pub para: Option<(Layout, Option<Align>)>,
}

impl Pending {
    /// The tags the next typed text gets, starting from those at the caret.
    pub fn resolve(&self, mut base: HashSet<String>) -> HashSet<String> {
        for e in &self.edits {
            match e {
                Edit::On(n) => {
                    base.insert(n.clone());
                }
                Edit::Off(n) => {
                    base.remove(n);
                }
                Edit::Clear(p) => base.retain(|n| !n.starts_with(p)),
            }
        }
        base
    }

    pub fn clear(&mut self) {
        self.edits.clear();
        self.para = None;
    }
}

#[derive(Default)]
pub struct Session {
    pub pending: RefCell<Pending>,
    /// Set while the editor itself changes the buffer (loading, list markers).
    pub busy: Cell<bool>,
    /// Where the last user insertion went, as (offset, characters), until `changed` styles it.
    pub inserted: Cell<Option<(i32, i32)>>,
}

impl Session {
    /// Runs `f` as the editor's own edit: it does not count as typing.
    pub fn quietly<R>(&self, f: impl FnOnce() -> R) -> R {
        let before = self.busy.replace(true);
        let out = f();
        self.busy.set(before);
        out
    }
}
