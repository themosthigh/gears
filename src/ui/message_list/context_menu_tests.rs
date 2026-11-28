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
