// DUMMY
//! Keeps the list box in step with the visible messages by removing and
//! inserting single rows, so appending a page never rebuilds what is shown.

use std::collections::{HashMap, HashSet};

use relm4::prelude::*;

use super::row::RowHandle;
use super::state::MessageList;
use super::MessageListWidgets;

#[derive(Debug, PartialEq)]
pub enum Op {
    Remove(String),
    Insert(usize, String),
}

/// Edits turning `old` into `want`, removals first and inserts ascending.
/// `None` when the surviving rows changed their relative order, which only
/// a full rebuild can fix.
pub fn plan(old: &[String], want: &[String]) -> Option<Vec<Op>> {
    let wanted: HashSet<&String> = want.iter().collect();
    let mut ops: Vec<Op> = old.iter().filter(|id| !wanted.contains(id)).map(|id| Op::Remove(id.clone())).collect();

    let survivors: Vec<&String> = old.iter().filter(|id| wanted.contains(id)).collect();
    let mut kept = 0;
    for (i, id) in want.iter().enumerate() {
        if survivors.get(kept) == Some(&id) {
            kept += 1;
        } else {
            ops.push(Op::Insert(i, id.clone()));
        }
    }
    (kept == survivors.len()).then_some(ops)
}

impl MessageList {
    /// Brings rows, date headings, selection marks and the toolbar up to date.
    pub(super) fn sync_rows(&mut self, w: &MessageListWidgets, sender: &ComponentSender<Self>) {
        if std::mem::take(&mut self.dirty) {
            self.reconcile(w, sender);
        }
        self.toolbar.update(
            self.selection.len(),
            self.selection.tri(&self.visible()),
            &super::actions::available(&self.view, &self.selected_rows()),
            &self.folders,
            &self.view,
        );
        self.footer.set(self.pager.footer(!self.rows.is_empty()));
    }

    fn reconcile(&mut self, w: &MessageListWidgets, sender: &ComponentSender<Self>) {
        let visible = self.visible();
        let by_id: HashMap<&str, _> = visible.iter().map(|m| (m.id.as_str(), m)).collect();
        // The header function reads this while rows are inserted below.
        *self.days.borrow_mut() = visible.iter().map(|m| (m.id.clone(), m.day.clone())).collect();

        let old: Vec<String> = self.rows.iter().map(|r| r.id.clone()).collect();
        let want: Vec<String> = visible.iter().map(|m| m.id.clone()).collect();

        let ops = plan(&old, &want).unwrap_or_else(|| {
            let mut all: Vec<Op> = old.iter().map(|id| Op::Remove(id.clone())).collect();
            all.extend(want.iter().enumerate().map(|(i, id)| Op::Insert(i, id.clone())));
            all
        });

        for op in ops {
            match op {
                Op::Remove(id) => {
                    if let Some(pos) = self.rows.iter().position(|r| r.id == id) {
                        w.list_box.remove(&self.rows.remove(pos).row);
                    }
                }
                Op::Insert(i, id) => {
                    let handle = RowHandle::build(by_id[id.as_str()], sender);
                    w.list_box.insert(&handle.row, i as i32);
                    if self.selected.as_deref() == Some(&id) {
                        w.list_box.select_row(Some(&handle.row));
                    }
                    self.rows.insert(i, handle);
                }
            }
        }

        let selecting = !self.selection.is_empty();
        for r in &self.rows {
            r.set_flags(by_id[r.id.as_str()]);
            r.set_selection(selecting, self.selection.contains(&r.id));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn appending_only_inserts_at_the_end() {
        let ops = plan(&v(&["a", "b"]), &v(&["a", "b", "c", "d"])).unwrap();
        assert_eq!(ops, [Op::Insert(2, "c".into()), Op::Insert(3, "d".into())]);
    }

    #[test]
    fn removal_and_middle_insert() {
        let ops = plan(&v(&["a", "b", "d"]), &v(&["a", "c", "d"])).unwrap();
        assert_eq!(ops, [Op::Remove("b".into()), Op::Insert(1, "c".into())]);
    }

    #[test]
    fn identical_lists_need_no_work() {
        assert_eq!(plan(&v(&["a", "b"]), &v(&["a", "b"])).unwrap(), []);
    }

    #[test]
    fn reordering_asks_for_a_rebuild() {
        assert!(plan(&v(&["a", "b"]), &v(&["b", "a"])).is_none());
    }
}
