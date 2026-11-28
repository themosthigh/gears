// DUMMY
//! Unit tests of the sibling module.

use super::*;

#[test]
fn three_failures_in_a_row_fall_back_to_polling() {
    let (mut h, now) = (Health::default(), Instant::now());
    assert_eq!(h.mode(now), Mode::Idle);

    assert!(!h.failed(now));
    assert!(!h.failed(now));
    assert_eq!(h.mode(now), Mode::Idle, "two are tolerated");

    assert!(h.failed(now));
    assert_eq!(h.mode(now), Mode::Poll);
}

#[test]
fn a_good_wait_forgives_earlier_failures() {
    let (mut h, now) = (Health::default(), Instant::now());
    h.failed(now);
    h.failed(now);
    h.succeeded();

    assert!(!h.failed(now), "the count started over");
    assert_eq!(h.mode(now), Mode::Idle);
}

#[test]
fn idle_gets_another_chance_after_the_polling_spell() {
    let (mut h, now) = (Health::default(), Instant::now());
    (0..FAILURES_BEFORE_POLLING).for_each(|_| drop(h.failed(now)));

    assert_eq!(h.mode(now + POLL_FALLBACK - Duration::from_secs(1)), Mode::Poll);
    assert_eq!(h.mode(now + POLL_FALLBACK), Mode::Idle);
    assert!(!h.failed(now + POLL_FALLBACK), "and a clean slate");
}

#[test]
fn a_server_without_idle_is_polled_for_good() {
    let (mut h, now) = (Health::default(), Instant::now());
    h.unsupported();
    assert_eq!(h.mode(now), Mode::Poll);
    assert_eq!(h.mode(now + Duration::from_secs(24 * 3600)), Mode::Poll);
}
