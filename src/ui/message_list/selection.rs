// DUMMY
//! Which rows are ticked. Pure, so the Gmail rules can be unit-tested.

use std::collections::HashSet;

use crate::mail::MessageSummary;

/// Entries of the select-all dropdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectKind {
    All,
    None,
    Read,
    Unread,
    Starred,
    Unstarred,
}

impl SelectKind {
    pub const ALL: [(SelectKind, &'static str); 6] = [
        (SelectKind::All, "All"),
        (SelectKind::None, "None"),
        (SelectKind::Read, "Read"),
        (SelectKind::Unread, "Unread"),
        (SelectKind::Starred, "Starred"),
        (SelectKind::Unstarred, "Unstarred"),
    ];

    fn matches(self, m: &MessageSummary) -> bool {
        match self {
            SelectKind::All => true,
            SelectKind::None => false,
            SelectKind::Read => !m.unread,
            SelectKind::Unread => m.unread,
            SelectKind::Starred => m.starred,
            SelectKind::Unstarred => !m.starred,
        }
    }
}

/// State of the select-all checkbox.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tri {
    None,
    Some,
    All,
}

#[derive(Default)]
pub struct Selection {
    ids: HashSet<String>,
    /// Last row ticked or clicked: the start of a Shift+click range.
    anchor: Option<String>,
}

impl Selection {
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn contains(&self, id: &str) -> bool {
        self.ids.contains(id)
    }

    pub fn clear(&mut self) {
        self.ids.clear();
        self.anchor = None;
    }

    pub fn toggle(&mut self, id: &str) {
        if !self.ids.remove(id) {
            self.ids.insert(id.to_string());
        }
        self.anchor = Some(id.to_string());
    }

    /// Adds every visible row between the anchor and `id`, both included.
    /// Without an anchor (or when it scrolled out of the view) it is a plain toggle.
    pub fn range_to(&mut self, rows: &[MessageSummary], id: &str) {
        let pos = |wanted: &str| rows.iter().position(|m| m.id == wanted);
        let (Some(to), Some(from)) = (pos(id), self.anchor.as_deref().and_then(pos)) else {
            return self.toggle(id);
        };
        for m in &rows[from.min(to)..=from.max(to)] {
            self.ids.insert(m.id.clone());
        }
        self.anchor = Some(id.to_string());
    }

    /// Replaces the selection with the visible rows of `kind`.
    pub fn select(&mut self, rows: &[MessageSummary], kind: SelectKind) {
        self.ids = rows.iter().filter(|m| kind.matches(m)).map(|m| m.id.clone()).collect();
        self.anchor = None;
    }

    /// Drops rows that are no longer visible (search typing, filters).
    pub fn retain_visible(&mut self, rows: &[MessageSummary]) {
        let visible: HashSet<&str> = rows.iter().map(|m| m.id.as_str()).collect();
        self.ids.retain(|id| visible.contains(id.as_str()));
    }

    pub fn tri(&self, rows: &[MessageSummary]) -> Tri {
        match rows.iter().filter(|m| self.contains(&m.id)).count() {
            0 => Tri::None,
            n if n == rows.len() => Tri::All,
            _ => Tri::Some,
        }
    }

    /// Selected ids in list order.
    pub fn ordered(&self, rows: &[MessageSummary]) -> Vec<String> {
        rows.iter().filter(|m| self.contains(&m.id)).map(|m| m.id.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<MessageSummary> {
        (0..6)
            .map(|i| MessageSummary {
                id: i.to_string(),
                unread: i % 2 == 0,
                starred: i < 2,
                ..Default::default()
            })
            .collect()
    }

    #[test]
    fn shift_range_runs_from_the_anchor_either_way() {
        let (r, mut s) = (rows(), Selection::default());
        s.toggle("1");
        s.range_to(&r, "4");
        assert_eq!(s.ordered(&r), ["1", "2", "3", "4"]);

        s.range_to(&r, "0");
        assert_eq!(s.len(), 5);
    }

    #[test]
    fn shift_without_anchor_toggles() {
        let (r, mut s) = (rows(), Selection::default());
        s.range_to(&r, "3");
        assert_eq!(s.ordered(&r), ["3"]);
    }

    #[test]
    fn select_kinds_pick_matching_rows() {
        let (r, mut s) = (rows(), Selection::default());
        for (kind, expected) in [
            (SelectKind::All, 6),
            (SelectKind::None, 0),
            (SelectKind::Read, 3),
            (SelectKind::Unread, 3),
            (SelectKind::Starred, 2),
            (SelectKind::Unstarred, 4),
        ] {
            s.select(&r, kind);
            assert_eq!(s.len(), expected, "{kind:?}");
        }
    }

    #[test]
    fn tri_state_follows_the_visible_rows() {
        let (r, mut s) = (rows(), Selection::default());
        assert_eq!(s.tri(&r), Tri::None);
        s.toggle("2");
        assert_eq!(s.tri(&r), Tri::Some);
        s.select(&r, SelectKind::All);
        assert_eq!(s.tri(&r), Tri::All);
    }

    #[test]
    fn hidden_rows_are_dropped() {
        let (r, mut s) = (rows(), Selection::default());
        s.select(&r, SelectKind::All);
        s.retain_visible(&r[..2]);
        assert_eq!(s.ordered(&r), ["0", "1"]);
    }
}
