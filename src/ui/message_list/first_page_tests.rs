// DUMMY
//! Unit tests of the sibling module (faker data only).

use fake::Fake;
use fake::faker::lorem::en::Sentence;
use fake::faker::name::en::Name;

use super::*;

fn rows(n: usize) -> Vec<MessageSummary> {
    (0..n)
        .map(|i| MessageSummary {
            id: format!("INBOX#{}", 100 - i),
            from: Name().fake(),
            subject: Sentence(2..5).fake(),
            unread: i % 2 == 0,
            ..Default::default()
        })
        .collect()
}

#[test]
fn an_identical_page_is_no_change() {
    let old = rows(30);
    assert!(diff(&old, &old.clone()).is_empty());
}

#[test]
fn a_new_row_on_top_is_the_only_difference() {
    let old = rows(5);
    let mut new = old.clone();
    new.insert(0, MessageSummary { id: "INBOX#101".into(), ..old[0].clone() });
    new.pop();

    let d = diff(&old, &new);
    assert_eq!(d.added, ["INBOX#101"]);
    assert_eq!(d.removed, ["INBOX#96"], "the oldest fell off the page");
    assert!(d.changed.is_empty());
}

#[test]
fn a_flag_change_names_that_row_only() {
    let old = rows(5);
    let mut new = old.clone();
    new[2].unread = !new[2].unread;

    let d = diff(&old, &new);
    assert_eq!(d, Delta { changed: vec![old[2].id.clone()], ..Default::default() });
}

#[test]
fn a_removed_row_is_named() {
    let old = rows(5);
    let mut new = old.clone();
    let gone = new.remove(1);

    assert_eq!(diff(&old, &new), Delta { removed: vec![gone.id], ..Default::default() });
}

#[test]
fn the_same_rows_in_another_order_are_applied() {
    let old = rows(3);
    let mut new = old.clone();
    new.swap(0, 2);

    assert!(!diff(&old, &new).is_empty());
}
