use super::*;
use crate::ui::reader::page::dark::check::text_pairs;
use crate::ui::reader::page::dark::fixtures::*;
use crate::ui::reader::page::dark::{CANVAS, LINK, TEXT};

fn run(html: &str) -> String {
    adapt(html, &mut Pal::new(CANVAS, TEXT, LINK), Budget::DEFAULT).expect("within budget")
}

/// Text with every tag removed.
fn text_of(html: &str) -> String {
    let mut out = String::new();
    for t in scan::scan(html, 1_000_000, Instant::now() + Duration::from_secs(5)).unwrap() {
        if let Tok::Text(x) = t {
            out.push_str(x);
        }
    }
    out
}

fn names_of(html: &str) -> Vec<String> {
    scan::scan(html, 1_000_000, Instant::now() + Duration::from_secs(5))
        .unwrap()
        .into_iter()
        .filter_map(|t| if let Tok::Tag(t) = t { Some(format!("{}{}", if t.closing { "/" } else { "" }, t.name)) } else { None })
        .collect()
}

#[test]
fn every_text_pair_in_the_fixtures_is_at_least_4_5_to_1() {
    for (name, html) in real_world() {
        let out = run(&html);
        let pairs = text_pairs(&out);
        assert!(!pairs.is_empty(), "{name}: no text found");
        for (what, ratio) in &pairs {
            println!("{ratio:6.2}:1 {name} {what}");
            assert!(*ratio >= 4.5, "{name}: {what} is {ratio:.2}:1");
        }
    }
}

#[test]
fn random_colours_always_end_up_readable() {
    for _ in 0..40 {
        let out = run(&generate_sample_page(12));
        for (what, ratio) in text_pairs(&out) {
            assert!(ratio >= 4.5, "{what} is {ratio:.2}:1 in {out}");
        }
    }
}

#[test]
fn the_transform_is_idempotent() {
    for (name, html) in real_world().into_iter().chain([("random", generate_sample_page(30))]) {
        let once = run(&html);
        assert_eq!(run(&once), once, "{name} changed on the second pass");
    }
}

#[test]
fn nothing_is_dropped_or_reordered() {
    for (name, html) in real_world().into_iter().chain([("random", generate_sample_page(30))]) {
        let out = run(&html);
        assert_eq!(text_of(&out), text_of(&html), "{name}: text changed");
        let before = names_of(&html);
        assert_eq!(names_of(&out), before, "{name}: tags changed");
    }
}

#[test]
fn light_backgrounds_go_dark_and_dark_text_goes_light() {
    let out = run("<div style=\"background-color:#ffffff;color:#000000\">x</div>");
    assert!(out.contains("background-color:#1b1b1b") && !out.contains("color:#000000"), "{out}");
    let (_, ratio) = &text_pairs(&out)[0];
    assert!(*ratio >= 4.5);
}

#[test]
fn hue_survives_the_move() {
    use crate::ui::reader::page::dark::oklab::to_lch;
    let out = run("<p style=\"color:#b00020\">x</p>");
    let hex = out.split("color:").nth(1).unwrap().split('"').next().unwrap();
    let c = super::super::color::parse(hex, false).unwrap().rgb;
    let (a, b) = (to_lch(c).h, to_lch(super::super::color::Rgb::new(0xb0, 0, 0x20)).h);
    assert!((a - b).abs() < 0.15, "hue moved from {b} to {a}");
}

#[test]
fn already_dark_mail_is_left_exactly_alone() {
    let html = real_world().into_iter().find(|(n, _)| *n == "already dark").unwrap().1;
    assert_eq!(run(&html), html);
}

#[test]
fn legacy_attributes_and_font_tags_are_adapted() {
    let out = run("<table bgcolor=\"#FFFFFF\"><tr><td><font color=\"#000000\">x</font></td></tr></table>");
    assert!(!out.contains("bgcolor=\"#FFFFFF\"") && !out.contains("color=\"#000000\""), "{out}");
}

#[test]
fn links_without_a_colour_on_a_mid_tone_background_are_lifted() {
    let out = run("<div style=\"background:#2a6fd0\"><a href=\"https://x.io\">x</a></div>");
    assert!(text_pairs(&out).iter().all(|(_, r)| *r >= 4.5), "{out}");
}

#[test]
fn blockquote_borders_keep_3_to_1() {
    let out = run("<blockquote style=\"border-left:3px solid #111\">x</blockquote>");
    let hex = out.split("solid ").nth(1).unwrap().split('"').next().unwrap();
    let c = super::super::color::parse(hex, false).unwrap().rgb;
    assert!(crate::ui::reader::page::dark::oklab::contrast(c, CANVAS) >= 3.0, "{out}");
}

#[test]
fn small_logos_get_a_chip_and_photos_do_not() {
    let out = run(&real_world().into_iter().find(|(n, _)| *n == "inline images").unwrap().1);
    assert_eq!(out.matches("data-gears-chip").count(), 1, "{out}");
    assert!(out.contains("alt=\"Acme logo\"") && out.contains("alt=\"photo\""));
    assert!(!out.contains("invert") && !out.contains("filter"));
}

#[test]
fn logos_on_an_author_dark_background_get_no_chip() {
    let out = run("<div style=\"background:#101820\"><img src=\"gears-cid:///l\" alt=\"logo\" width=\"100\" height=\"30\"></div>");
    assert!(!out.contains("data-gears-chip"));
}

#[test]
fn style_blocks_are_recoloured_too() {
    let out = run("<style>p{color:#000;background:#fff}</style><p>x</p>");
    assert!(!out.contains("#fff}") && !out.contains("color:#000;"), "{out}");
}

#[test]
fn over_budget_input_gives_up_instead_of_guessing() {
    let mut pal = Pal::new(CANVAS, TEXT, LINK);
    let big = "<p>x</p>".repeat(100_000);
    assert!(adapt(&big, &mut pal, Budget::DEFAULT).is_none());

    let deep = "<div>".repeat(1000);
    assert!(adapt(&deep, &mut pal, Budget::DEFAULT).is_none());
    assert!(adapt("<p>x</p>", &mut pal, Budget { time: Duration::ZERO, ..Budget::DEFAULT }).is_none(), "a spent time budget gives up");
}

#[test]
fn hostile_markup_never_panics_and_keeps_its_text() {
    for _ in 0..300 {
        let html = generate_sample_markup(60);
        if let Some(out) = adapt(&html, &mut Pal::new(CANVAS, TEXT, LINK), Budget::DEFAULT) {
            assert_eq!(text_of(&out), text_of(&html), "text changed for {html:?}");
            assert_eq!(run(&out), out, "not idempotent on {html:?}");
        }
    }
}

#[test]
fn unterminated_and_odd_input_passes_through() {
    for html in ["", "<", "<p style=\"color:#000", "<!-- x", "<style>p{color:#000", "a < b > c", "<p style='color:#000;background:#fff'>é😀</p>"] {
        let out = run(html);
        assert!(out.contains(text_of(html).trim()) || text_of(html).trim().is_empty(), "{html:?} -> {out:?}");
    }
}

#[test]
fn quadratic_looking_input_stays_within_the_time_budget() {
    let start = Instant::now();
    let hostile = "<a b=\"".repeat(60_000);
    let _ = adapt(&hostile, &mut Pal::new(CANVAS, TEXT, LINK), Budget::DEFAULT);
    assert!(start.elapsed() < Duration::from_secs(2), "took {:?}", start.elapsed());
}
