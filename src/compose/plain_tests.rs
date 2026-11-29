use super::*;
use fake::faker::lorem::en::Paragraph;
use fake::Fake;

#[test]
fn wraps_at_78_columns() {
    let text: String = Paragraph(8..12).fake();

    let out = to_plain(&format!("<p>{text}</p>"));

    assert!(out.lines().count() > 1);
    assert!(out.lines().all(|l| l.chars().count() <= WIDTH), "{out}");
}

#[test]
fn keeps_paragraphs_lists_and_quotes_readable() {
    let out = to_plain("<p>one</p><p>two<br>three</p><ul><li>a</li><li>b</li></ul><blockquote>quoted</blockquote>");

    assert!(out.contains("one") && out.contains("three"));
    assert!(out.contains("* a") && out.contains("* b"), "{out}");
    assert!(out.lines().any(|l| l.starts_with('>') && l.contains("quoted")), "{out}");
}

#[test]
fn entities_are_decoded_and_links_keep_their_url() {
    let out = to_plain(r#"<p>Tom &amp; Jerry <a href="https://example.com/x">site</a></p>"#);

    assert!(out.contains("Tom & Jerry") && out.contains("https://example.com/x"), "{out}");
}

#[test]
fn empty_input_is_empty() {
    assert_eq!(to_plain(""), "");
}

#[test]
fn fallback_strips_tags() {
    assert_eq!(strip_fallback("a<b>c</b>d"), "acd");
}

#[test]
fn outgoing_parts_are_sanitized_and_have_a_text_twin() {
    let (html, plain) = outgoing_parts("<p>Hi <b>you</b></p><script>alert(1)</script><img src=\"http://x.test/p.png\">");
    assert!(!html.contains("script") && !html.contains("<img"), "{html}");
    // NOTE: html2text marks bold with asterisks.
    assert_eq!(plain, "Hi **you**");
}
