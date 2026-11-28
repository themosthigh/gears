// DUMMY
//! Unit tests of the pure sync decisions.

use super::*;

fn q(filter: Filter, text: &str) -> MailQuery {
    MailQuery { filter, text: text.into() }
}

#[test]
fn the_star_colon_quirk_is_filtered_and_gaps_are_cut() {
    // `UID 50:*` on a mailbox whose newest UID is 40 answers with 40.
    assert_eq!(new_mail(&[40], 50), NewMail { fetch: vec![], gap: false, total: 0 });
    assert_eq!(new_mail(&[50, 52, 51, 40], 50).fetch, vec![52, 51, 50]);

    let many: Vec<u32> = (1000..2000).collect();
    let n = new_mail(&many, 1000);
    assert!(n.gap && n.total == 1000);
    assert_eq!((n.fetch.len(), n.fetch[0], *n.fetch.last().unwrap()), (GAP_MAX, 1999, 1500));
}

#[test]
fn the_first_sync_looks_back_further_when_uids_are_sparse() {
    assert_eq!(initial_from(10_000, 0), 9_400);
    assert_eq!(initial_from(10_000, 1), 7_600);
    assert_eq!(initial_from(100, 0), 1);
    assert_eq!(initial_from(1, 3), 1);
}

#[test]
fn the_floor_only_joins_the_old_window_after_the_last_chunk() {
    assert_eq!(floor_after(900, false, Some(100), false), 900);
    assert_eq!(floor_after(850, true, Some(100), false), 100);
    assert_eq!(floor_after(850, true, Some(100), true), 850, "a gap cuts the old window off");
    assert_eq!(floor_after(850, true, None, false), 850);
}

#[test]
fn flags_diff_only_inside_the_window() {
    let cached = [(10, true, false), (11, false, true), (12, false, false), (2, true, true)];
    let server = FlagSets { unseen: vec![11, 12, 2], flagged: vec![10, 12] };

    let d = flag_diff(&cached, &server, 10);
    assert_eq!(d.unread_off, vec![10]);
    assert_eq!(d.unread_on, vec![11, 12]);
    assert_eq!(d.starred_on, vec![10, 12]);
    assert_eq!(d.starred_off, vec![11]);
    assert!(flag_diff(&[(5, true, true)], &FlagSets { unseen: vec![5], flagged: vec![5] }, 1).is_empty());
}

#[test]
fn reconcile_when_the_count_does_not_add_up_or_is_old() {
    assert!(!needs_reconcile(100, 3, 103, 1_000, 1_100));
    assert!(needs_reconcile(100, 3, 102, 1_000, 1_100), "one was expunged or moved");
    assert!(needs_reconcile(100, 0, 100, 0, 1_000_000), "never compared");
    assert_eq!(expunged(&[1, 2, 3], &[1, 3]), vec![2]);
    assert_eq!(missing(&[1, 3], &[1, 2, 3, 4], 2), vec![4, 2]);
}

#[test]
fn freshness_follows_the_age() {
    assert!(is_fresh(1_000, 1_029));
    assert!(!is_fresh(1_000, 1_030));
    assert!(!is_fresh(0, 5));
}

#[test]
fn the_window_answers_everything_except_free_text() {
    assert!(scope("inbox", &q(Filter::All, "invoice"), 0).is_none());
    assert!(scope("inbox", &q(Filter::All, "  "), 0).unwrap().claims_window);

    let unread = scope("mb:Work", &q(Filter::Unread, ""), 0).unwrap();
    assert_eq!((unread.base.as_str(), unread.unread, unread.claims_window), ("mb:Work", Some(true), false));

    let starred = scope("starred", &q(Filter::Unread, ""), 0).unwrap();
    assert_eq!((starred.base.as_str(), starred.starred, starred.unread), ("all", Some(true), Some(true)));

    let today = scope("today", &q(Filter::All, ""), 777).unwrap();
    assert_eq!((today.base.as_str(), today.since, today.claims_window), ("all", Some(777), false));
}
