use fake::Fake;

use super::*;

const HEAD: f64 = 60.0;

/// Cards of random heights, stacked from `y = 12`, the open flags as given.
fn generate_sample_spans(open: &[bool]) -> Vec<Span> {
    let mut y = 12.0;
    open.iter()
        .map(|&o| {
            let h: f64 = (300.0..900.0).fake();
            let s = Span { top: y, bottom: y + h, open: o };
            y += h;
            s
        })
        .collect()
}

#[test]
fn nothing_is_pinned_before_the_first_header_scrolls_off() {
    let spans = generate_sample_spans(&[true, true]);
    assert_eq!(pinned(&spans, 0.0, HEAD), None);
    assert_eq!(pinned(&spans, spans[0].top, HEAD), None, "at the exact top the real header is still there");
    assert_eq!(pinned(&[], 100.0, HEAD), None);
}

#[test]
fn an_open_card_pins_its_header_while_its_body_scrolls() {
    let spans = generate_sample_spans(&[true]);
    let mid = (spans[0].top + spans[0].bottom) / 2.0;
    assert_eq!(pinned(&spans, mid, HEAD), Some(Pinned { index: 0, offset: 0.0 }));
}

#[test]
fn the_next_header_pushes_the_pinned_one_up_and_away() {
    let spans = generate_sample_spans(&[true, true]);
    let end = spans[0].bottom;

    // Half a header from the end: pushed up by half.
    let p = pinned(&spans, end - HEAD / 2.0, HEAD).expect("still pinned");
    assert_eq!(p.index, 0);
    assert!((p.offset + HEAD / 2.0).abs() < 1e-9);

    // The next card's top reaches the viewport: it takes over, pinned from offset 0.
    let p = pinned(&spans, end + 1.0, HEAD).expect("the next card pins");
    assert_eq!(p, Pinned { index: 1, offset: 0.0 });
}

#[test]
fn folded_cards_never_pin_and_do_not_inherit_the_previous_pin() {
    let spans = generate_sample_spans(&[true, false]);
    assert_eq!(pinned(&spans, spans[1].top + 1.0, HEAD), None);
    assert_eq!(pinned(&generate_sample_spans(&[false]), 500.0, HEAD), None);
}

#[test]
fn a_card_no_taller_than_its_header_has_nothing_to_pin() {
    let spans = [Span { top: 0.0, bottom: HEAD, open: true }];
    assert_eq!(pinned(&spans, 10.0, HEAD), None);
}

#[test]
fn past_the_last_card_nothing_is_pinned() {
    let spans = generate_sample_spans(&[true]);
    assert_eq!(pinned(&spans, spans[0].bottom + 50.0, HEAD), None);
}

#[test]
fn reveal_scrolls_only_when_the_header_and_some_body_are_not_in_view() {
    // In view with room for the body: leave the reader's position alone.
    assert_eq!(reveal(200.0, HEAD, 0.0, 800.0, 8.0, 120.0), None);
    // Below the fold, or too close to the bottom edge to show any body: bring it to the top.
    assert_eq!(reveal(900.0, HEAD, 0.0, 800.0, 8.0, 120.0), Some(892.0));
    assert_eq!(reveal(700.0, HEAD, 0.0, 800.0, 8.0, 120.0), Some(692.0));
    // Scrolled past it: back up to it.
    assert_eq!(reveal(100.0, HEAD, 400.0, 800.0, 8.0, 120.0), Some(92.0));
    // Never a negative position.
    assert_eq!(reveal(3.0, HEAD, 400.0, 800.0, 8.0, 120.0), Some(0.0));
}
