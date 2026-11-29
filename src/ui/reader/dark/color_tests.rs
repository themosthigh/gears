use super::*;
use crate::ui::reader::page::dark::fixtures::generate_sample_hex;

fn rgb(s: &str) -> Rgb {
    parse(s, false).unwrap_or_else(|| panic!("{s} should parse")).rgb
}

#[test]
fn hex_forms() {
    assert_eq!(rgb("#fff"), Rgb::new(255, 255, 255));
    assert_eq!(rgb("#1a2B3c"), Rgb::new(0x1a, 0x2b, 0x3c));
    assert_eq!(parse("#0008", false).unwrap().alpha, 136.0 / 255.0);
    assert_eq!(parse("#11223380", false).unwrap().rgb, Rgb::new(0x11, 0x22, 0x33));
    for bad in ["#", "#12", "#12345", "#gggggg", "#1234567"] {
        assert!(parse(bad, false).is_none(), "{bad}");
    }
}

#[test]
fn functional_forms() {
    assert_eq!(rgb("rgb(10, 20, 30)"), Rgb::new(10, 20, 30));
    assert_eq!(rgb("rgb(10 20 30)"), Rgb::new(10, 20, 30));
    assert_eq!(rgb("rgb(100%, 0%, 0%)"), Rgb::new(255, 0, 0));
    assert_eq!(parse("rgba(0,0,0,.5)", false).unwrap().alpha, 0.5);
    assert_eq!(parse("rgb(0 0 0 / 25%)", false).unwrap().alpha, 0.25);
    assert_eq!(rgb("hsl(0, 100%, 50%)"), Rgb::new(255, 0, 0));
    assert_eq!(rgb("hsl(120deg 100% 25%)"), Rgb::new(0, 128, 0));
    assert_eq!(rgb("hsla(240,100%,50%,1)"), Rgb::new(0, 0, 255));
}

#[test]
fn named_and_keywords() {
    assert_eq!(rgb("Navy"), Rgb::new(0, 0, 128));
    assert_eq!(rgb("rebeccapurple"), Rgb::new(0x66, 0x33, 0x99));
    assert_eq!(parse("transparent", false).unwrap().alpha, 0.0);
    for bad in ["currentcolor", "inherit", "var(--x)", "", "notacolour", "rgb(1,2)", "rgb(a,b,c)"] {
        assert!(parse(bad, false).is_none(), "{bad}");
    }
}

#[test]
fn legacy_attributes_may_omit_the_hash() {
    assert!(parse("ffffff", false).is_none());
    assert_eq!(parse("FFFFFF", true).unwrap().rgb, Rgb::new(255, 255, 255));
}

#[test]
fn random_colours_round_trip_and_junk_never_panics() {
    for _ in 0..200 {
        let h = generate_sample_hex();
        assert_eq!(rgb(&h).hex(), h);
    }
    for junk in ["rgb(", "rgb()", "hsl(,,)", &"(".repeat(500), "rgb(1e999,0,0)", "hsl(nan,1,1)"] {
        let _ = parse(junk, true);
    }
}
