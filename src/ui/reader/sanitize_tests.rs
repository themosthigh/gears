use fake::Fake;
use fake::faker::internet::en::DomainSuffix;
use fake::faker::lorem::en::Sentence;
use fake::rand::SeedableRng;
use fake::rand::rngs::StdRng;

use super::*;

/// A generated https URL; only the shape of the markup around it is fixed.
fn generate_sample_url(rng: &mut StdRng) -> String {
    let suffix: String = DomainSuffix().fake_with_rng(rng);
    format!("https://cdn.example.{suffix}/logo.png?id=42")
}

fn generate_sample_text(rng: &mut StdRng) -> String {
    Sentence(3..6).fake_with_rng(rng)
}

fn rng() -> StdRng {
    StdRng::seed_from_u64(5)
}

#[test]
fn scripts_frames_forms_and_handlers_are_stripped() {
    let text = generate_sample_text(&mut rng());
    let html = format!(
        "<p onclick=\"steal()\">{text}</p><script>alert(1)</script><iframe src=\"https://x.io\"></iframe>\
         <form action=\"https://x.io\"><input name=a></form><object data=\"x\"></object>\
         <base href=\"https://x.io/\"><meta http-equiv=\"refresh\" content=\"0;url=https://x.io\">"
    );
    let out = clean(&html).html;

    assert!(out.contains(&text));
    for bad in ["<script", "alert", "<iframe", "<form", "<input", "<object", "<base", "<meta", "onclick"] {
        assert!(!out.contains(bad), "{bad} survived in {out}");
    }
}

#[test]
fn only_web_and_mail_links_survive() {
    let out = clean(
        "<a href=\"javascript:alert(1)\">a</a><a href=\"data:text/html,x\">b</a><a href=\"/rel\">c</a>\
         <a href=\"https://ok.io\">d</a><a href=\"mailto:me@ok.io\">e</a>",
    )
    .html;

    assert!(!out.contains("javascript") && !out.contains("data:") && !out.contains("/rel"), "{out}");
    assert!(out.contains("https://ok.io") && out.contains("mailto:me@ok.io"));
    assert!(out.contains("noopener"), "{out}");
}

#[test]
fn remote_images_are_rewritten_and_counted() {
    let url = generate_sample_url(&mut rng());
    let c = clean(&format!("<img src=\"{url}\" alt=\"logo\">"));

    assert_eq!(c.remote_images, 1);
    assert!(!c.html.contains("https://"), "{}", c.html);
    let src = c.html.split("src=\"").nth(1).and_then(|s| s.split('"').next()).expect("src");
    assert_eq!(decode_remote(src.trim_start_matches("gears-img:")), Some(url));
}

#[test]
fn cid_images_map_to_the_inline_scheme_without_counting_as_remote() {
    let c = clean("<img src=\"cid:logo@gears\">");
    assert_eq!(c.remote_images, 0);
    assert!(c.html.contains("gears-cid:///logo@gears"), "{}", c.html);
}

#[test]
fn data_images_stay_but_svg_and_other_schemes_go() {
    let out = clean(
        "<img src=\"data:image/png;base64,AAAA\"><img src=\"data:image/svg+xml;base64,AAAA\">\
         <img src=\"ftp://x.io/a.png\"><img src=\"/relative.png\">",
    )
    .html;

    assert_eq!(out.matches("data:image/png").count(), 1);
    assert!(!out.contains("svg") && !out.contains("ftp") && !out.contains("relative"), "{out}");
}

#[test]
fn tracking_pixels_are_dropped_but_real_images_stay() {
    let url = generate_sample_url(&mut rng());
    let html = format!(
        "<img src=\"{url}?px\" width=\"1\" height=\"1\"><img src=\"{url}?a\" HEIGHT=0>\
         <img src=\"{url}?b\" style=\"width:1px;height:1px\"><img src=\"{url}?c\" width=\"600\" style=\"max-width:1px\">\
         <img src=\"{url}?d\" width=\"100%\">"
    );
    let c = clean(&html);

    assert_eq!(c.remote_images, 2, "{}", c.html);
}

#[test]
fn inline_styles_are_kept() {
    let out = clean("<p style=\"color:#333\">x</p>").html;
    assert!(out.contains("style=\"color:#333\""), "{out}");
}

#[test]
fn remote_urls_survive_a_round_trip_with_their_case() {
    let url = "https://Mixed.Case.io/Path/Img.PNG?Token=AbC";
    let enc = encode_remote(url);
    assert_eq!(decode_remote(enc.trim_start_matches("gears-img:")), Some(url.to_string()));
}

#[test]
fn decoding_refuses_anything_but_http() {
    for bad in ["file:///etc/passwd", "ftp://x.io/a", "javascript:1"] {
        let enc = encode_remote(bad);
        assert_eq!(decode_remote(enc.trim_start_matches("gears-img:")), None, "{bad}");
    }
    assert_eq!(decode_remote("not base64!"), None);
}

#[test]
fn the_policy_never_allows_the_network() {
    assert!(CSP.contains("default-src 'none'"));
    assert!(!CSP.contains("http"));
    assert!(CSP.contains("script-src 'none'"));
}

#[test]
fn blanking_removes_every_remote_url_and_keeps_the_rest() {
    let mut r = rng();
    let (a, b) = (generate_sample_url(&mut r), generate_sample_text(&mut r));
    let c = clean(&format!("<p>{b}</p><img src=\"{a}\"><img src=\"{a}?2\"><img src=\"cid:x@y\">"));
    let blank = blank_remote(&c.html);

    assert!(!blank.contains("gears-img"), "{blank}");
    assert_eq!(blank.matches("data:image/gif").count(), 2);
    assert!(blank.contains(&b) && blank.contains("gears-cid:///x@y"));
    assert_eq!(blank_remote("no images here"), "no images here");
}
