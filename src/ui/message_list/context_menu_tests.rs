// DUMMY
//! Unit tests of the sibling module.

use super::*;
use crate::mail::MessageSummary;
use crate::ui::message_list::actions::available;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn row_in_selection_acts_on_all_of_it() {
    assert_eq!(targets(&s(&["1", "2", "3"]), "2"), s(&["1", "2", "3"]));
}

#[test]
fn other_rows_act_alone() {
    assert_eq!(targets(&s(&["1", "2"]), "9"), s(&["9"]));
    assert_eq!(targets(&[], "9"), s(&["9"]));
}

fn list(view: &str, n: usize, row_selected: bool) -> Vec<Entry> {
    let rows = vec![MessageSummary::default(); n];
    let refs: Vec<&MessageSummary> = rows.iter().collect();
    entries(&available(view, &refs), n, row_selected, true)
}

#[test]
fn single_row_gets_open_and_reply_but_no_heading() {
    let e = list("inbox", 1, false);
    assert!(e.contains(&Entry::Open) && e.contains(&Entry::Reply));
    assert!(!e.iter().any(|x| matches!(x, Entry::Heading(_))));
    assert!(e.contains(&Entry::Select(true)));
}

#[test]
fn selection_menu_has_heading_and_no_open() {
    let e = list("inbox", 3, true);
    assert_eq!(e[0], Entry::Heading(3));
    assert!(!e.contains(&Entry::Open) && !e.contains(&Entry::Reply));
    assert!(e.contains(&Entry::Select(false)));
}

#[test]
fn entries_follow_the_folder() {
    assert!(!list("archive", 1, false).contains(&Entry::Archive));
    assert!(list("spam", 1, false).contains(&Entry::NotSpam));
    assert!(!list("spam", 1, false).contains(&Entry::Spam));
    assert!(list("trash", 1, false).contains(&Entry::Delete(true)));
    assert!(list("inbox", 1, false).contains(&Entry::Delete(false)));
}

#[test]
fn read_only_sources_keep_the_non_writing_entries() {
    let writes: Vec<Entry> = list("inbox", 1, false).into_iter().filter(Entry::is_write).collect();
    assert!(writes.contains(&Entry::Archive) && writes.contains(&Entry::Delete(false)));
    assert!(writes.contains(&Entry::Read) || writes.contains(&Entry::Unread));

    for keep in [Entry::Open, Entry::Reply, Entry::Select(true), Entry::SelectAll, Entry::Separator, Entry::Heading(2)] {
        assert!(!keep.is_write(), "{keep:?} must stay usable");
    }
}

#[test]
fn archive_and_trash_views_offer_the_way_back() {
    assert!(list("archive", 1, false).contains(&Entry::Unarchive));
    assert!(!list("archive", 1, false).contains(&Entry::Archive));
    assert!(list("trash", 1, false).contains(&Entry::Untrash));
    // Neither shows up elsewhere.
    for view in ["inbox", "all", "spam"] {
        let l = list(view, 1, false);
        assert!(!l.contains(&Entry::Unarchive) && !l.contains(&Entry::Untrash), "{view}");
    }
}
