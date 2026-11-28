// DUMMY
//! Unit tests of the sibling module.

use super::*;

fn page(n: usize, next: Option<&str>) -> anyhow::Result<Page<MessageSummary>> {
    let items = (0..n).map(|i| MessageSummary { id: i.to_string(), ..Default::default() }).collect();
    Ok(Page { items, next: next.map(Into::into) })
}

#[test]
fn cursors_chain_and_the_end_stops_requests() {
    let mut p = Pager::default();
    p.reset();

    let (g, r) = p.request(false).unwrap();
    assert_eq!((r.cursor.clone(), r.limit), (None, PAGE_SIZE));
    assert!(p.request(false).is_none(), "one request in flight at a time");

    assert!(matches!(p.arrive(g, page(30, Some("30"))), Arrived::Items(i) if i.len() == 30));
    let (g, r) = p.request(false).unwrap();
    assert_eq!(r.cursor.as_deref(), Some("30"));

    p.arrive(g, page(5, None));
    assert!(p.done());
    assert!(p.request(false).is_none());
    assert_eq!(p.footer(true), FooterState::End);
}

#[test]
fn stale_generations_are_dropped() {
    let mut p = Pager::default();
    p.reset();
    let (old, _) = p.request(false).unwrap();

    p.reset();
    assert!(matches!(p.arrive(old, page(3, None)), Arrived::Stale));
    assert!(!p.done());
    assert!(p.request(false).is_some(), "the new generation is not blocked by the old request");
}

#[test]
fn failures_block_auto_loads_until_retried() {
    let mut p = Pager::default();
    p.reset();
    let (g, _) = p.request(false).unwrap();

    assert!(matches!(p.arrive(g, Err(anyhow::anyhow!("offline"))), Arrived::Failed(_)));
    assert_eq!(p.footer(true), FooterState::Failed);
    assert!(p.request(true).is_none());
    assert!(p.request(false).is_some());
}

#[test]
fn auto_loads_are_capped_until_the_user_scrolls() {
    let mut p = Pager::default();
    p.reset();

    for _ in 0..MAX_AUTO_PAGES {
        let (g, _) = p.request(true).unwrap();
        p.arrive(g, page(1, Some("x")));
    }
    assert!(p.request(true).is_none());
    assert_eq!(p.footer(false), FooterState::More);

    p.user_scrolled();
    assert!(p.request(true).is_some());
}

#[test]
fn near_bottom_geometry() {
    assert!(!near_bottom(0.0, 0.0, 0.0), "unrealised list");
    assert!(!near_bottom(0.0, 800.0, 3000.0));
    assert!(near_bottom(1100.0, 800.0, 3000.0));
    assert!(near_bottom(0.0, 800.0, 900.0), "short list");
}

fn offline() -> anyhow::Result<Page<MessageSummary>> {
    Err(crate::mail::MailError::Network("down".into()).into())
}

#[test]
fn saved_rows_come_first_and_the_server_page_replaces_them() {
    let mut p = Pager::default();
    p.reset();
    let (g, _) = p.request(false).unwrap();

    assert!(matches!(p.arrive_cached(g, page(30, Some("30")).ok()), Arrived::Items(i) if i.len() == 30));
    assert!(p.request(false).is_none(), "still waiting for the server");

    assert!(matches!(p.arrive(g, page(30, Some("31"))), Arrived::Replace(i) if i.len() == 30));
    let (_, r) = p.request(false).unwrap();
    assert_eq!(r.cursor.as_deref(), Some("31"), "the cursor is the server's, not the saved page's");

    // Later pages append as usual.
    assert!(matches!(p.arrive(g, page(5, None)), Arrived::Items(_)));
}

#[test]
fn an_empty_or_missing_saved_page_is_not_shown() {
    let mut p = Pager::default();
    p.reset();
    let (g, _) = p.request(false).unwrap();

    assert!(matches!(p.arrive_cached(g, None), Arrived::Items(i) if i.is_empty()));
    assert!(matches!(p.arrive_cached(g, page(0, None).ok()), Arrived::Items(i) if i.is_empty()));
    assert!(matches!(p.arrive(g, offline()), Arrived::Failed(_)), "nothing saved: the error page");
}

#[test]
fn a_server_error_keeps_the_saved_rows_and_a_retry_replaces_them() {
    let mut p = Pager::default();
    p.reset();
    let (g, _) = p.request(false).unwrap();
    p.arrive_cached(g, page(10, None).ok());

    match p.arrive(g, offline()) {
        Arrived::Kept(t) => assert_eq!(t, OFFLINE_TOAST),
        other => panic!("expected Kept, got {other:?}"),
    }
    assert_eq!(p.footer(true), FooterState::Failed);

    let (_, r) = p.request(false).unwrap();
    assert!(r.refresh && r.cursor.is_none(), "a retry asks the server again");
    assert!(matches!(p.arrive(g, page(12, None)), Arrived::Replace(i) if i.len() == 12));

    // Other failures say what happened instead.
    let mut q = Pager::default();
    q.reset();
    let (g, _) = q.request(false).unwrap();
    q.arrive_cached(g, page(3, None).ok());
    assert!(matches!(q.arrive(g, Err(anyhow::anyhow!("odd"))), Arrived::Kept(t) if t == "odd"));
}

#[test]
fn stale_epochs_are_dropped_for_saved_and_server_pages() {
    let mut p = Pager::default();
    p.reset();
    let (old, _) = p.request(false).unwrap();
    p.reset();

    assert!(matches!(p.arrive_cached(old, page(5, None).ok()), Arrived::Stale));
    assert!(matches!(p.arrive(old, page(5, None)), Arrived::Stale));
    assert!(matches!(p.arrive(old, offline()), Arrived::Stale));
}

#[test]
fn only_the_refresh_button_forces_the_server() {
    let mut p = Pager::default();
    p.reset();
    assert!(!p.request(false).unwrap().1.refresh);

    p.refresh();
    let (g, r) = p.request(false).unwrap();
    assert!(r.refresh);
    p.arrive(g, page(30, Some("30")));
    assert!(!p.request(false).unwrap().1.refresh, "the next page is an ordinary one");
}

#[test]
fn saved_rows_show_a_hint_instead_of_the_loading_spinner() {
    let mut p = Pager::default();
    p.reset();
    let (g, _) = p.request(false).unwrap();
    assert_eq!(p.footer(false), FooterState::Loading, "nothing to show yet");

    p.arrive_cached(g, page(30, Some("30")).ok());
    assert_eq!(p.footer(true), FooterState::Updating);

    p.arrive(g, page(30, Some("30")));
    assert_eq!(p.footer(true), FooterState::Hidden);
}

#[test]
fn a_refresh_that_keeps_its_rows_compares_instead_of_blanking() {
    let mut p = Pager::default();
    p.reset();
    let (g, _) = p.request(false).unwrap();
    p.arrive(g, page(30, Some("30")));

    p.refresh_keeping_rows();
    let (g, r) = p.request(false).unwrap();
    assert!(r.refresh && r.cursor.is_none());
    assert_eq!(p.footer(true), FooterState::Updating);

    // The saved page must not be appended a second time.
    assert!(matches!(p.arrive_cached(g, page(30, Some("30")).ok()), Arrived::Items(i) if i.is_empty()));
    assert!(matches!(p.arrive(g, page(30, Some("30"))), Arrived::Replace(i) if i.len() == 30));
}
