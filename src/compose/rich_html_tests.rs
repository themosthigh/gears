use super::*;
use crate::compose::html_out::sanitize_outgoing;
use crate::compose::rich_parse::parse;

/// Writing then reading gives back the same document.
fn round_trips(html: &str) {
    let doc = parse(html);
    assert_eq!(parse(&to_html(&doc)), doc, "{html}");
}

#[test]
fn documents_survive_a_round_trip() {
    for html in [
        "<p>plain</p>",
        "<p><br></p>",
        "<p>a <b>b <i>c</i></b> <u>d</u> <s>e</s></p>",
        "<p><a href=\"https://a.io/?x=1&amp;y=2\">link</a></p>",
        "<p><span style=\"color: #ff0000; background-color: blue; font-family: Mono; font-size: 24px\">x</span></p>",
        "<ul><li>a</li><li>b</li></ul><ol><li>c</li></ol>",
        "<ul><li>a</li><ul><li>nested</li></ul></ul>",
        "<p>mine</p><blockquote><p>old</p><blockquote><p>older</p></blockquote></blockquote>",
        "<p style=\"text-align: right; margin-left: 48px\">x</p>",
        "<p>a</p><p><br></p><p>b</p>",
    ] {
        round_trips(html);
    }
}

#[test]
fn text_is_escaped() {
    let doc = parse("<p>1 &lt; 2 &amp; &quot;3&quot;</p>");
    assert_eq!(to_html(&doc), "<p>1 &lt; 2 &amp; &quot;3&quot;</p>");
}

#[test]
fn output_passes_the_outgoing_sanitizer_unchanged() {
    let doc = parse("<p style=\"text-align: center\"><a href=\"https://a.io\">a</a> <b>b</b></p><ul><li>c</li></ul>");
    let html = to_html(&doc);
    // NOTE: the sanitizer adds `rel` to links; compare after reading both back.
    assert_eq!(parse(&sanitize_outgoing(&html)), doc);
}

#[test]
fn consecutive_blocks_share_one_container() {
    let html = to_html(&parse("<ul><li>a</li><li>b</li></ul>"));
    assert_eq!(html.matches("<ul>").count(), 1);
}
