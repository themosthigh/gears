use super::*;
use crate::ui::reader::page::dark::fixtures::*;

fn kind(html: &str) -> Kind {
    analyse(html).0
}

#[test]
fn mail_without_author_colours_is_plain() {
    let t = generate_sample_text();
    assert_eq!(kind(&format!("<p>{t}</p><table><tr><td>{t}</td></tr></table><font face=\"Arial\">{t}</font>")), Kind::Plain);
    // Transparent and borders alone are not colours of the author's design.
    assert_eq!(kind("<div style=\"background:transparent;border-left:1px solid #ccc\">x</div>"), Kind::Plain);
}

#[test]
fn text_colours_or_light_backgrounds_alone_are_adaptable() {
    for html in ["<p style=\"color:#222\">x</p>", "<td bgcolor=\"#ffffff\">x</td>", "<font color=\"red\">x</font>", "<div style=\"background-color:#fafafa\">x</div>"] {
        assert_eq!(kind(html), Kind::Adaptable, "{html}");
    }
}

#[test]
fn the_real_world_samples_classify_as_expected() {
    for (name, html) in real_world() {
        let want = if name == "gmail reply" { Kind::Plain } else { Kind::Adaptable };
        assert_eq!(kind(&html), want, "{name}: {:?}", analyse(&html).1);
    }
}

#[test]
fn gradients_and_background_images_are_designed() {
    for html in ["<div style=\"background:linear-gradient(#fff,#000)\">x</div>", "<td style=\"background-image:url(gears-img:///a)\">x</td>"] {
        assert_eq!(kind(html), Kind::Designed, "{html}");
    }
}

#[test]
fn many_coloured_blocks_make_a_designed_layout() {
    let cells: String = (0..14).map(|i| format!("<td bgcolor=\"#f{i:x}f{i:x}f{i:x}\">x</td>")).collect();
    assert_eq!(kind(&format!("<table><tr>{cells}</tr></table>")), Kind::Designed);

    let few_colours: String = (0..14).map(|_| "<td bgcolor=\"#ffffff\">x</td>".to_string()).collect();
    assert_eq!(kind(&few_colours), Kind::Designed, "more than 12 backgrounds");
}

#[test]
fn wide_banners_on_light_backgrounds_are_designed() {
    let img = "<img src=\"gears-img:///a\" width=\"600\">";
    assert_eq!(kind(&format!("<td bgcolor=\"#fff\">{img}{img}</td>")), Kind::Designed);
    assert_eq!(kind(&format!("<td bgcolor=\"#fff\">{img}</td>")), Kind::Adaptable);
}

#[test]
fn huge_input_is_designed_not_analysed() {
    assert_eq!(kind(&"<p>x</p>".repeat(100_000)), Kind::Designed);
}

#[test]
fn random_pages_never_panic() {
    for _ in 0..200 {
        analyse(&generate_sample_markup(80));
    }
}
