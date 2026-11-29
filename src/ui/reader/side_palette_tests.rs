use super::*;
use crate::ui::reader::palette::{contrast, hex, over, scaled, Rgba};

const TEXT: f64 = 4.5;
const UI: f64 = 3.0;

/// (what, ratio, floor) of every text and component pair of both panes and themes.
fn pairs() -> Vec<(String, f64, f64)> {
    let mut out = vec![];
    for class in [SIDEBAR_CLASS, LIST_CLASS] {
        for dark in [false, true] {
            let (bg, fg) = colours(class, dark);
            let (bg, fg) = (hex(bg), hex(fg));
            let on = |a: f64| over(scaled(fg, a), bg);
            let name = |w: &str| format!("{class} {} {w}", if dark { "dark" } else { "light" });

            let mut add = |what: &str, text: Rgba, ground: Rgba, floor: f64| {
                out.push((name(what), contrast(over(text, ground), ground), floor));
            };
            for (state, ground) in [("rest", bg), ("hover", on(HOVER_ALPHA)), ("selected", on(SELECTED_ALPHA)), ("pressed", on(PRESSED_ALPHA))] {
                add(&format!("text on {state}"), fg, ground, TEXT);
                add(&format!("snippet/date on {state}"), scaled(fg, META_ALPHA), ground, TEXT);
                add(&format!("heading on {state}"), scaled(fg, HEADING_ALPHA), ground, TEXT);
                add(&format!("focus ring on {state}"), scaled(fg, FOCUS_ALPHA), ground, UI);
            }
            // The count badge paints text and a 12% fill of the foreground over the pane.
            add("badge text", fg, on(0.12), TEXT);
        }
    }
    out
}

#[test]
fn every_pane_pair_meets_aa_in_both_themes() {
    let all = pairs();
    for (what, ratio, floor) in &all {
        println!("{ratio:6.2}:1 (needs {floor}) {what}");
    }
    let failing: Vec<String> = all.iter().filter(|(_, r, f)| r < f).map(|(w, r, f)| format!("{w}: {r:.2} < {f}")).collect();
    assert!(failing.is_empty(), "below WCAG AA: {failing:?}");
}

#[test]
fn the_panes_use_only_their_tokens() {
    let css = css();

    // No theme colours: they are what changes with the window size.
    for banned in ["@sidebar_bg_color", "@sidebar_fg_color", "@view_bg_color", "@view_fg_color", "@window_bg_color", "@window_fg_color", "@card_bg_color", "@headerbar_bg_color", "@accent", "currentColor", "#", "rgb"] {
        assert!(!css.contains(banned), "{banned} in the pane rules");
    }

    // Every colour reference is one of the four tokens.
    let allowed: Vec<&str> = PANES.iter().flat_map(|(_, bg, fg)| [*bg, *fg]).collect();
    for part in css.split('@').skip(1) {
        let name: String = part.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        assert!(allowed.contains(&name.as_str()), "unknown colour @{name}");
    }

    // Both panes paint themselves and their rows with the tokens.
    for (class, bg, _) in PANES {
        assert!(css.contains(&format!(".{class} {{")) || css.contains(&format!(".{class},")));
        assert!(css.contains(&format!("background-color: @{bg};")));
    }
}

#[test]
fn the_tokens_are_defined_per_theme_and_are_neutral_greys() {
    for dark in [false, true] {
        let defs = define(dark);
        for (_, bg, fg) in PANES {
            assert!(defs.contains(&format!("@define-color {bg} ")) && defs.contains(&format!("@define-color {fg} ")));
        }
    }
    assert_ne!(define(false), define(true));

    for class in [SIDEBAR_CLASS, LIST_CLASS] {
        for dark in [false, true] {
            let (bg, fg) = colours(class, dark);
            for c in [hex(bg), hex(fg)] {
                assert!(c.0 == c.1 && c.1 == c.2, "{bg}/{fg} is not a plain grey");
            }
        }
    }
}

#[test]
fn the_row_checked_rule_no_longer_uses_the_accent() {
    // It moved into the list pane's rules, as an alpha of the grey foreground.
    assert!(!crate::ui::components::style::css().contains("row-checked"));
    assert!(css().contains(".row-checked"));
}

/// (selector, body) of every rule in a stylesheet.
fn rules_of(css: &str) -> Vec<(String, String)> {
    css.split('}').filter_map(|r| r.split_once('{')).map(|(s, b)| (s.to_string(), b.to_string())).collect()
}

#[test]
fn header_bars_have_no_border_divider_or_shadow() {
    for (name, css) in [("panes", css()), ("reader", crate::ui::reader::style::rules())] {
        let mut seen = 0;
        for (sel, body) in rules_of(&css) {
            if !["headerbar", ".top-bar", ".bottom-bar", "searchbar"].iter().any(|b| sel.contains(b)) {
                continue;
            }
            seen += 1;
            for decl in body.split(';').map(str::trim) {
                if decl.starts_with("border") || decl.starts_with("box-shadow") {
                    assert!(decl.ends_with(": none"), "{name}: `{decl}` on {}", sel.trim());
                }
                assert!(!decl.starts_with("outline"), "{name}: `{decl}` on {}", sel.trim());
            }
        }
        assert!(seen > 0, "{name} has bar rules");
    }
}

#[test]
fn a_checked_header_button_has_no_background() {
    for (name, css) in [("panes", css()), ("reader", crate::ui::reader::style::rules())] {
        let rules: Vec<_> = rules_of(&css).into_iter().filter(|(s, _)| s.contains("headerbar button:checked")).collect();
        assert!(!rules.is_empty(), "{name} neutralises :checked");
        assert!(rules.iter().all(|(_, b)| b.contains("background: none")), "{name}");
    }
}
