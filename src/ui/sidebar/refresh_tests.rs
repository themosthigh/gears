use super::*;

#[test]
fn the_button_shows_a_spinner_only_while_reloading() {
    assert_eq!(page(true), "busy");
    assert_eq!(page(false), "idle");
    assert_ne!(tip(true), tip(false));
}

#[test]
fn a_click_shows_the_spinner_at_once_and_an_instant_reload_cannot_hide_it() {
    let mut s = Spin::default();
    let g = s.start();
    assert!(s.shown());

    // The list was done before the minimum passed: still shown.
    s.list(true);
    s.list(false);
    assert!(s.shown());

    s.min_elapsed(g);
    assert!(!s.shown());
}

#[test]
fn it_waits_for_the_list_after_the_minimum() {
    let mut s = Spin::default();
    let g = s.start();
    s.list(true);
    s.min_elapsed(g);
    assert!(s.shown(), "the list is still loading");
    s.list(false);
    assert!(!s.shown());
}

#[test]
fn a_reload_the_list_starts_on_its_own_spins_too() {
    let mut s = Spin::default();
    assert!(s.list(true).is_some() && s.shown());
    assert!(s.list(true).is_none(), "already shown: no new timers");
}

#[test]
fn it_can_never_stay_up() {
    let mut s = Spin::default();
    let g = s.start();
    s.list(true);
    s.min_elapsed(g);
    s.give_up(g);
    assert!(!s.shown(), "the fallback ends a reload that never answers");

    // Timers of a spin that was replaced or reset are ignored.
    let old = s.start();
    let new = s.start();
    s.give_up(old);
    assert!(s.shown());
    s.reset();
    s.min_elapsed(new);
    assert!(!s.shown());
    s.give_up(new);
    assert!(!s.shown());
}
