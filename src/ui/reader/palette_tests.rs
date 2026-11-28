use super::web::{self, QUOTE_BORDER};
use super::*;
use crate::ui::compose::editor_page;
use crate::ui::compose::format_style::{FIELD_LINE_ALPHA, STRIP_ALPHA};

/// WCAG AA: text 4.5:1, components (icons, focus rings, borders that carry meaning) 3:1.
const TEXT: f64 = 4.5;
const UI: f64 = 3.0;

/// (what, ratio, floor) of every pair, for one theme.
fn pairs(t: &Theme) -> Vec<(String, f64, f64)> {
    let mut out: Vec<(String, f64, f64)> = vec![];
    let mut add = |what: &str, fg: Rgba, bg: Rgba, floor: f64| {
        // The text is painted over its own background before it is compared.
        let shown = over(fg, bg);
        out.push((format!("{} {what}", t.name), contrast(shown, bg), floor));
    };

    let page = over(t.bg, t.bg);
    let (hover, pressed) = (over(scaled(t.fg, HOVER_ALPHA), page), over(scaled(t.fg, PRESSED_ALPHA), page));
    let (chip, chip_hover) = (over(scaled(t.fg, CHIP_ALPHA), page), over(scaled(t.fg, CHIP_HOVER_ALPHA), page));
    let meta = scaled(t.fg, META_ALPHA);

    add("sender on card", t.fg, page, TEXT);
    add("sender on hover", t.fg, hover, TEXT);
    add("sender on pressed", t.fg, pressed, TEXT);
    add("snippet/date/to-me on card", meta, page, TEXT);
    add("snippet/date/to-me on hover", meta, hover, TEXT);
    add("snippet/date/to-me on pressed", meta, pressed, TEXT);
    add("chevron on card", meta, page, UI);
    add("chevron on pressed", meta, pressed, UI);
    add("native chip text", t.fg, chip, TEXT);
    add("native chip text, hover/open", t.fg, chip_hover, TEXT);
    add("focus outline on card", t.accent, page, UI);
    add("focus outline on hover", t.accent, hover, UI);
    // The composer: icons and drop-down text sit on the format strip, the recipient line is an input.
    let strip = over(scaled(t.fg, STRIP_ALPHA), page);
    add("format strip icons", t.fg, strip, UI);
    add("format strip drop-down text", t.fg, strip, TEXT);
    add("recipient line underline", scaled(t.fg, FIELD_LINE_ALPHA), page, UI);
    add("plain-text quote block", t.fg, over(scaled(t.fg, 0.06), page), TEXT);
    out
}

/// The web page, on the canvas it gets in each theme.
fn web_pairs() -> Vec<(String, f64, f64)> {
    let mut out = vec![];
    let cases = [
        ("light", web::LIGHT, hex("#ffffff")),
        ("dark", web::DARK, DARK.bg),
        // Designed mail in dark mode is shown on white paper with the light colours.
        ("dark, designed mail", web::LIGHT, hex("#ffffff")),
    ];

    // The reply editor's own page, on its canvas: text, placeholder, link, quote rule.
    for (name, c) in [("light", editor_page::LIGHT), ("dark", editor_page::DARK)] {
        let canvas = hex(c[0]);
        for (what, fg, floor) in [("text", c[1], TEXT), ("placeholder", c[2], TEXT), ("link", c[3], TEXT), ("quote rule", c[4], UI)] {
            out.push((format!("editor {name} {what}"), contrast(hex(fg), canvas), floor));
        }
    }

    for (name, s, canvas) in cases {
        let mut add = |what: &str, fg: &str, bg: Rgba, floor: f64| out.push((format!("web {name} {what}"), contrast(hex(fg), bg), floor));
        add("body text", s.text, canvas, TEXT);
        add("chip text", s.text, hex(s.chip), TEXT);
        add("chip text, hover/open", s.text, hex(s.chip_hover), TEXT);
        add("focus ring", s.focus, canvas, UI);
        add("quote left border", QUOTE_BORDER, canvas, UI);
    }
    out
}

#[test]
fn every_text_and_component_pair_meets_aa_in_both_themes() {
    let all: Vec<_> = pairs(&LIGHT).into_iter().chain(pairs(&DARK)).chain(web_pairs()).collect();

    for (what, ratio, floor) in &all {
        println!("{ratio:6.2}:1 (needs {floor}) {what}");
    }
    let failing: Vec<String> = all.iter().filter(|(_, r, f)| r < f).map(|(w, r, f)| format!("{w}: {r:.2} < {f}")).collect();
    assert!(failing.is_empty(), "below WCAG AA: {failing:?}");
}

#[test]
fn the_old_dim_label_would_have_failed_in_light_mode() {
    // 0.55 opacity over a 0.8 foreground: why `thread-meta` exists.
    let shown = over(scaled(LIGHT.fg, 0.55), LIGHT.bg);
    assert!(contrast(shown, LIGHT.bg) < TEXT);
}

#[test]
fn the_maths_matches_known_ratios() {
    let (black, white) = (hex("#000000"), hex("#ffffff"));
    assert!((contrast(black, white) - 21.0).abs() < 0.01);
    assert!((contrast(hex("#767676"), white) - 4.54).abs() < 0.01);
    assert_eq!(over((0.0, 0.0, 0.0, 0.5), white).0.round(), 128.0);
}

#[test]
fn the_css_uses_the_tokens_and_no_hardcoded_colours() {
    let css = super::super::style::css();

    assert!(css.contains(&format!("alpha(@view_fg_color, {META_ALPHA})")));
    assert!(css.contains(&format!("alpha(@view_fg_color, {DIVIDER_ALPHA})")));
    assert!(!css.contains('#') && !css.contains("rgb"), "colours must come from theme variables");
}

#[test]
fn the_page_carries_the_palette() {
    let doc = super::super::page::document("<p>x</p>", false);
    assert!(doc.contains(web::LIGHT.chip) && doc.contains(QUOTE_BORDER));
    assert!(super::super::page::document("<p>x</p>", true).contains(web::DARK.chip));
}
