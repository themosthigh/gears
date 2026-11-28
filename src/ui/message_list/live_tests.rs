// DUMMY
//! Unit tests of the sibling module (faker data only).

use fake::Fake;
use fake::faker::lorem::en::Sentence;
use fake::faker::name::en::Name;

use super::*;

/// Rows with ids `INBOX#hi` down to `INBOX#(hi - n + 1)`, newest first.
fn generate_sample_rows(hi: u32, n: u32) -> Vec<MessageSummary> {
    (0..n)
        .map(|i| MessageSummary {
            id: format!("INBOX#{}", hi - i),
            from: Name().fake(),
            subject: Sentence(2..5).fake(),
            unread: true,
            ..Default::default()
        })
        .collect()
}

fn ids(rows: &[MessageSummary]) -> Vec<&str> {
    rows.iter().map(|m| m.id.as_str()).collect()
}

#[test]
fn new_rows_go_on_top_in_order() {
    let mut all = generate_sample_rows(10, 5);
    let fresh = generate_sample_rows(12, 7);

    let delta = apply_head(&mut all, fresh);
    assert_eq!(delta.added, ["INBOX#12", "INBOX#11"]);
    assert_eq!(ids(&all), ["INBOX#12", "INBOX#11", "INBOX#10", "INBOX#9", "INBOX#8", "INBOX#7", "INBOX#6"]);
}

#[test]
fn a_page_without_news_changes_nothing() {
    let mut all = generate_sample_rows(10, 5);
    let before = all.clone();

    let delta = apply_head(&mut all, before.clone());
    assert!(delta.is_empty());
    assert_eq!(all, before);

    assert!(apply_head(&mut all, vec![]).is_empty());
    assert_eq!(all, before);
}

#[test]
fn rows_past_the_boundary_are_left_alone() {
    // An older row that came back (say, unread again) sits below the boundary.
    let mut all = generate_sample_rows(10, 5);
    let mut fresh = generate_sample_rows(11, 1);
    fresh.extend(generate_sample_rows(10, 2));
    fresh.push(MessageSummary { id: "INBOX#2".into(), ..Default::default() });

    let delta = apply_head(&mut all, fresh);
    assert_eq!(delta.added, ["INBOX#11"]);
    assert_eq!(all.len(), 6);
    assert!(!all.iter().any(|m| m.id == "INBOX#2"));
}

#[test]
fn an_empty_list_takes_the_whole_page() {
    let mut all = vec![];
    let delta = apply_head(&mut all, generate_sample_rows(3, 3));
    assert_eq!(delta.added.len(), 3);
    assert_eq!(all.len(), 3);
}

#[test]
fn a_page_sharing_nothing_with_a_filled_list_is_a_gap() {
    let all = generate_sample_rows(100, 30);
    assert!(has_gap(&all, &generate_sample_rows(200, 30)));
    assert!(!has_gap(&all, &generate_sample_rows(105, 30)), "the boundary is on the page");
    assert!(!has_gap(&[], &generate_sample_rows(200, 30)), "nothing to be cut off from");
    assert!(!has_gap(&all, &[]));
}

#[test]
fn a_new_row_of_a_conversation_may_be_a_reply_and_restarts_the_list() {
    let all = generate_sample_rows(100, 30);

    let mut fresh = generate_sample_rows(101, 31);
    assert!(!has_gap(&all, &fresh), "a plain new message just goes on top");

    fresh[0].thread_count = 2;
    assert!(has_gap(&all, &fresh), "the reply replaces an older row, so the page is taken whole");

    fresh[0].thread_count = 1;
    fresh[5].thread_count = 3;
    assert!(!has_gap(&all, &fresh), "rows past the boundary are not new");
}

#[test]
fn live_rows_are_skipped_while_searching() {
    assert!(should_apply("", ""));
    assert!(should_apply("  ", ""));
    assert!(!should_apply("invoice", ""));
    assert!(!should_apply("", "invoice"));
}
