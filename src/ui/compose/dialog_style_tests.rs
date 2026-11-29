use super::*;
use crate::ui::reader::palette::{DARK, LIGHT, META_ALPHA, Theme, contrast, over, scaled};

const TEXT: f64 = 4.5;
const UI: f64 = 3.0;

/// (what, ratio, floor) of every pair this window adds, for one theme.
fn pairs(t: &Theme) -> Vec<(String, f64, f64)> {
    let page = over(t.bg, t.bg);
    // The scrim over the worst thing under it: text drawn in the foreground colour.
    let scrim = over(scaled(t.bg, SCRIM_ALPHA), t.fg);
    let scrim = (scrim.0, scrim.1, scrim.2, 1.0);
    let at = |what: &str, fg, bg, floor| (format!("{} {what}", t.name), contrast(over(fg, bg), bg), floor);

    vec![
        at("field label on surface", scaled(t.fg, META_ALPHA), page, TEXT),
        at("Cc/Bcc links on surface", t.accent, page, TEXT),
        at("drop label over text under the scrim", t.fg, scrim, TEXT),
        at("drop outline over text under the scrim", t.accent, scrim, UI),
    ]
}

#[test]
fn every_new_pair_meets_aa_in_both_themes() {
    let all: Vec<_> = [&LIGHT, &DARK].into_iter().flat_map(pairs).collect();
    for (what, ratio, floor) in &all {
        println!("{ratio:6.2}:1 (needs {floor}) {what}");
    }
    let failing: Vec<String> = all.iter().filter(|(_, r, f)| r < f).map(|(w, r, f)| format!("{w}: {r:.2} < {f}")).collect();
    assert!(failing.is_empty(), "below WCAG AA: {failing:?}");
}

#[test]
fn the_window_paints_the_shared_surface_and_no_hardcoded_colour() {
    let css = css();
    assert!(css.contains(&format!("background-color: @{SURFACE_NAME}")));
    for banned in ["#", "rgb", "@card_bg_color", "@window_bg_color", "@headerbar_bg_color"] {
        assert!(!css.contains(banned), "{banned} in the window rules");
    }
}

#[test]
fn bars_are_flat() {
    let css = css();
    assert!(css.contains(&format!(".{WINDOW_CLASS} headerbar {{ border: none; box-shadow: none; }}")));
}

#[test]
fn the_window_node_keeps_its_shadow_border_and_corners() {
    let css = css();
    // The rule whose selector is exactly the window class.
    let start = css.find(&format!(".{WINDOW_CLASS} {{")).expect("window rule");
    let rule = &css[start..start + css[start..].find('}').expect("rule end")];
    for banned in ["box-shadow", "border", "outline"] {
        assert!(!rule.contains(banned), "{banned} on the window node would remove the window shadow");
    }
}
