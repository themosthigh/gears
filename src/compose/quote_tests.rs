use super::*;
use fake::faker::internet::en::SafeEmail;
use fake::faker::lorem::en::Sentence;
use fake::faker::name::en::Name;
use fake::Fake;

fn generate_sample_quoted() -> Quoted {
    Quoted {
        from_name: Name().fake(),
        from_email: SafeEmail().fake(),
        date: "Mon, 3 Nov 2025 at 10:15".into(),
        subject: Sentence(2..4).fake(),
        to: SafeEmail().fake(),
        text: format!("{}\n{}", Sentence(3..5).fake::<String>(), Sentence(3..5).fake::<String>()),
    }
}

#[test]
fn reply_has_attribution_and_blockquote() {
    let q = generate_sample_quoted();

    let html = reply_block(&q);

    assert!(html.starts_with("<div>On Mon, 3 Nov 2025 at 10:15, "));
    assert!(html.contains("&lt;") && html.contains("wrote:</div><blockquote>"));
    assert!(html.ends_with("</blockquote>") && html.contains("<br>"));
}

#[test]
fn hostile_content_is_escaped_everywhere() {
    let evil = "<script>alert(1)</script><img src=x onerror=y>\"'&";
    let q = Quoted { from_name: evil.into(), from_email: evil.into(), date: evil.into(), subject: evil.into(), to: evil.into(), text: evil.into() };

    for html in [reply_block(&q), forward_block(&q)] {
        assert!(!html.contains("<script") && !html.contains("<img") && !html.contains("onerror=y>"), "{html}");
        assert!(html.contains("&lt;script&gt;"));
    }
}

#[test]
fn line_endings_become_breaks() {
    let q = Quoted { text: "a\r\nb\rc\nd".into(), ..Default::default() };

    assert!(reply_block(&q).contains("a<br>b<br>c<br>d"));
}

#[test]
fn forward_lists_the_original_headers() {
    let q = generate_sample_quoted();

    let html = forward_block(&q);

    assert!(html.contains("Forwarded message"));
    for part in ["From: ", "Date: Mon, 3 Nov 2025", "Subject: ", "To: "] {
        assert!(html.contains(part), "{part}");
    }
}

#[test]
fn sender_without_name_or_email() {
    assert_eq!(attribution(&Quoted { from_email: "a@b.co".into(), date: "d".into(), ..Default::default() }), "On d, a@b.co wrote:");
    assert_eq!(attribution(&Quoted { from_name: "Al".into(), date: "d".into(), ..Default::default() }), "On d, Al wrote:");
}
