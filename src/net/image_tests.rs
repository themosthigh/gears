use super::*;

/// A tiny but valid-looking PNG header followed by filler.
fn generate_sample_png(extra: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend(std::iter::repeat_n(7u8, extra));
    bytes
}

#[test]
fn only_plain_https_urls_are_fetched() {
    assert!(checked_url("https://lh3.googleusercontent.com/a/abc=s96-c").is_some());
    assert!(checked_url("http://lh3.googleusercontent.com/a/abc").is_none());
    assert!(checked_url("https://user:pw@lh3.googleusercontent.com/a").is_none());
    assert!(checked_url("https://127.0.0.1/a").is_none());
    assert!(checked_url("https://[::1]/a").is_none());
    assert!(checked_url("file:///etc/passwd").is_none());
    assert!(checked_url("not a url").is_none());
}

#[test]
fn content_type_must_be_a_bitmap_image() {
    assert!(is_image_type("image/jpeg"));
    assert!(is_image_type("Image/PNG; charset=binary"));
    assert!(!is_image_type("image/svg+xml"));
    assert!(!is_image_type("text/html"));
    assert!(!is_image_type(""));
}

#[test]
fn redirects_stay_on_the_same_https_host_and_are_bounded() {
    let from = Url::parse("https://lh3.googleusercontent.com/a").unwrap();
    let same = Url::parse("https://lh3.googleusercontent.com/b").unwrap();
    let other = Url::parse("https://evil.example/b").unwrap();
    let plain = Url::parse("http://lh3.googleusercontent.com/b").unwrap();

    assert!(allows_hop(&from, &same, 1));
    assert!(!allows_hop(&from, &other, 1));
    assert!(!allows_hop(&from, &plain, 1));
    assert!(!allows_hop(&from, &same, MAX_HOPS + 1));
}

#[test]
fn body_must_start_like_an_image() {
    assert!(looks_like_image(&generate_sample_png(4)));
    assert!(looks_like_image(&[0xFF, 0xD8, 0xFF, 0xE0, 0]));
    assert!(!looks_like_image(b"<html>"));
    assert!(!looks_like_image(b""));
}
