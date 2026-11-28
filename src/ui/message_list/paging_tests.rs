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
