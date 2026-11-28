use fake::Fake;

use super::*;
use crate::ui::message_list::actions::{apply_local, restore};

/// Generated rows, the first `unread` of them unread.
fn generate_sample_rows(n: usize, unread: usize) -> Vec<MessageSummary> {
    (0..n)
        .map(|i| MessageSummary { id: format!("INBOX#{}", (1u32..9_000).fake::<u32>() + i as u32 * 10_000), unread: i < unread, ..Default::default() })
        .collect()
}

#[test]
fn on_marks_an_unread_row_read_through_the_bulk_path() {
    let mut rows = generate_sample_rows(4, 2);
    let id = rows[0].id.clone();

    let action = on_open(true, true, &rows, &id).expect("opening an unread row marks it");
    assert_eq!(action, BulkAction::MarkRead);

    // The same optimistic change `bulk.rs::run` makes, and its rollback.
    let before = rows.clone();
    let undo = apply_local(&mut rows, std::slice::from_ref(&id), &action);
    assert!(!rows[0].unread);
    restore(&mut rows, undo);
    assert_eq!(rows, before);
}

#[test]
fn off_does_nothing_at_all() {
    let rows = generate_sample_rows(4, 4);
    let before = rows.clone();

    assert_eq!(on_open(false, true, &rows, &rows[1].id), None, "no wire command, no local change");
    assert_eq!(rows, before);
}

#[test]
fn read_rows_unknown_ids_and_flagless_sources_are_left_alone() {
    let rows = generate_sample_rows(3, 1);
    assert_eq!(on_open(true, true, &rows, &rows[2].id), None, "already read");
    assert_eq!(on_open(true, true, &rows, "INBOX#0"), None, "not in the list");
    assert_eq!(on_open(true, false, &rows, &rows[0].id), None, "the source cannot keep the flag");
}
