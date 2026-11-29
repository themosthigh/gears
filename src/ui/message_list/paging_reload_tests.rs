//! Unit tests of `Pager::reloading`, the refresh button's signal.

use super::*;

fn page(n: usize, next: Option<&str>) -> anyhow::Result<Page<MessageSummary>> {
    let items = (0..n).map(|i| MessageSummary { id: i.to_string(), ..Default::default() }).collect();
    Ok(Page { items, next: next.map(Into::into) })
}

#[test]
fn only_the_first_page_counts_as_reloading() {
    let mut p = Pager::default();
    p.reset();
    assert!(!p.reloading());

    let (g, _) = p.request(false).unwrap();
    assert!(p.reloading());
    p.arrive(g, page(30, Some("30")));
    assert!(!p.reloading());

    // Scrolling for more is not a reload.
    let (g, _) = p.request(false).unwrap();
    assert!(!p.reloading());
    p.arrive(g, page(5, None));
}

#[test]
fn a_failure_or_a_reset_ends_reloading() {
    let mut p = Pager::default();
    p.reset();
    let (g, _) = p.request(false).unwrap();
    p.arrive(g, Err(anyhow::anyhow!("boom")));
    assert!(!p.reloading());

    let (_, _) = p.request(false).unwrap();
    assert!(p.reloading());
    p.reset();
    assert!(!p.reloading(), "an account switch must not leave it spinning");
}
