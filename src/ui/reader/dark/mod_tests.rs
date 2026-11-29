use super::*;
use crate::ui::reader::palette;

fn generate_sample_pair() -> (String, String) {
    let t = fixtures::generate_sample_text();
    (format!("<p>{t}</p>"), format!("<p style=\"color:#000;background:#fff\">{t}</p>"))
}

#[test]
fn the_dark_page_colours_match_the_palette() {
    let p = palette::DARK.bg;
    assert_eq!((f64::from(CANVAS.r), f64::from(CANVAS.g), f64::from(CANVAS.b)), (p.0, p.1, p.2));
    assert_eq!(CANVAS.hex(), palette::SURFACE_DARK);
    assert_eq!(TEXT.hex(), palette::web::DARK.text);
    assert_eq!(LINK.hex(), palette::web::DARK.focus);
}

#[test]
fn plain_mail_is_themed_and_adaptable_mail_is_adapted() {
    let (plain, coloured) = generate_sample_pair();
    let body = Body::new(plain.clone());
    assert_eq!(body.resolve(true, BodyTheme::Adapt), (Look::Theme { dark: true }, plain.as_str()));

    let body = Body::new(coloured.clone());
    let (look, html) = body.resolve(true, BodyTheme::Adapt);
    assert_eq!(look, Look::Adapted);
    assert_ne!(html, coloured);
}

#[test]
fn designed_mail_stays_on_paper_unless_the_policy_says_otherwise() {
    let designed = format!("<div style=\"background:linear-gradient(#fff,#eee)\">{}</div>", fixtures::generate_sample_text());
    let body = Body::new(designed.clone());
    assert_eq!(body.kind(), Kind::Designed);
    assert_eq!(body.resolve(true, BodyTheme::Adapt), (Look::Paper, designed.as_str()));
    assert_eq!(body.resolve(true, BodyTheme::FollowTheme).0, Look::Adapted);
}

#[test]
fn the_policy_decides_and_light_themes_never_change_a_thing() {
    let (_, coloured) = generate_sample_pair();
    let body = Body::new(coloured);
    assert_eq!(body.resolve(true, BodyTheme::OriginalOnWhite).0, Look::Paper);
    assert_eq!(body.resolve(true, BodyTheme::FollowTheme).0, Look::Adapted);
    assert_eq!(body.resolve(false, BodyTheme::FollowTheme).0, Look::Theme { dark: false });
    assert_eq!(body.resolve(false, BodyTheme::OriginalOnWhite).0, Look::Theme { dark: false });
}

#[test]
fn a_blown_budget_falls_back_to_the_original_on_white() {
    let huge = format!("<p style=\"color:#000\">x</p>{}", "<p>x</p>".repeat(100_000));
    let body = Body::new(huge.clone());
    let (look, html) = body.resolve(true, BodyTheme::FollowTheme);
    assert_eq!((look, html.len()), (Look::Paper, huge.len()));
}
