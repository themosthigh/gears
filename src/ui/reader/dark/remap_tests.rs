use super::*;
use crate::ui::reader::page::dark::fixtures::generate_sample_hex;
use crate::ui::reader::page::dark::{CANVAS, TEXT, color};

fn c(s: &str) -> Rgb {
    color::parse(s, false).unwrap().rgb
}

#[test]
fn white_becomes_the_canvas_and_tints_become_faint_panels() {
    let white = surface(c("#ffffff"), TEXT);
    assert!(contrast(white, CANVAS) < 1.3, "white lands near the canvas");
    let tint = surface(c("#e8f0fe"), TEXT);
    assert!(!is_light(tint) && contrast(tint, TEXT) >= 4.5);
}

#[test]
fn dark_backgrounds_are_not_inverted() {
    for dark in ["#101820", "#000000", "#222233", "#3a3a3a"] {
        assert_eq!(surface(c(dark), TEXT), c(dark), "{dark}");
    }
}

#[test]
fn surfaces_always_carry_the_default_text() {
    for _ in 0..300 {
        let s = surface(c(&generate_sample_hex()), TEXT);
        assert!(contrast(s, TEXT) >= 4.5, "{s:?}");
    }
}

#[test]
fn text_that_already_reads_is_untouched_and_the_rest_is_lifted() {
    assert_eq!(text_on(c("#ffffff"), CANVAS), c("#ffffff"));
    let lifted = text_on(c("#000000"), CANVAS);
    assert!(contrast(lifted, CANVAS) >= 4.5 && luminance_of(lifted) > 0.5);
    // Dark text is mirrored, not just nudged to the first grey that passes.
    assert!(luminance_of(text_on(c("#222222"), CANVAS)) > 0.3);
}

fn luminance_of(c: Rgb) -> f64 {
    crate::ui::reader::page::dark::oklab::luminance(c)
}

#[test]
fn lifted_text_is_stable_and_meets_the_floor_on_any_background() {
    for _ in 0..300 {
        let (fg, bg) = (c(&generate_sample_hex()), c(&generate_sample_hex()));
        let out = text_on(fg, bg);
        assert!(contrast(out, bg) >= 4.5, "{fg:?} on {bg:?} -> {out:?}");
        assert_eq!(text_on(out, bg), out, "second pass moved it");
    }
}

#[test]
fn strong_borders_reach_3_to_1() {
    let b = strong_border(c("#111111"), CANVAS);
    assert!(contrast(b, CANVAS) >= 3.0);
    assert_eq!(strong_border(c("#cccccc"), CANVAS), c("#cccccc"));
}
