use super::*;
use fake::faker::lorem::en::Sentence;
use fake::Fake;

fn generate_sample_text() -> String {
    Sentence(3..6).fake()
}

#[test]
fn keeps_plain_formatting() {
    let t = generate_sample_text();
    let html = format!("<div><b>{t}</b> <i>x</i> <u>y</u> <s>z</s><br><ul><li>a</li></ul><blockquote>q</blockquote></div>");

    assert_eq!(sanitize_outgoing(&html), html.replace("<br>", "<br>"));
}

#[test]
fn strips_scripts_with_their_content() {
    let out = sanitize_outgoing("a<script>alert(1)</script>b<style>p{background:url(http://x)}</style>c");

    assert_eq!(out, "abc");
}

#[test]
fn strips_event_handlers_and_unknown_attributes() {
    let out = sanitize_outgoing(r#"<p onclick="x()" id="i" class="c" onmouseover="y">hi</p><span onerror="z">s</span>"#);

    assert_eq!(out, "<p>hi</p><span>s</span>");
}

#[test]
fn drops_images_and_remote_loaders() {
    for html in [
        r#"<img src="http://t.example/p.gif">"#,
        r#"<img src="data:image/png;base64,AAAA" onerror="x()">"#,
        r#"<img src=x onerror=alert(1)>"#,
        r#"<iframe src="http://x"></iframe><object data="x"></object><embed src="x"><video src="x"></video>"#,
        r#"<link rel="stylesheet" href="http://x"><meta http-equiv="refresh" content="0;url=x"><form action="x"><input></form>"#,
        r#"<svg onload="x()"><image href="http://x"/></svg><math><mi>x</mi></math>"#,
    ] {
        let out = sanitize_outgoing(html);

        for bad in ["<img", "<iframe", "<object", "<embed", "<video", "<link", "<meta", "<form", "<input", "<svg", "onerror", "onload", "http:"] {
            assert!(!out.contains(bad), "{bad} survived in {out}");
        }
    }
}

#[test]
fn unsafe_links_lose_their_href() {
    for href in [
        "javascript:alert(1)", " JaVaScRiPt:alert(1)", "java\tscript:alert(1)", "java&#x09;script:alert(1)", "data:text/html,<script>x</script>",
        "vbscript:x", "file:///etc/passwd", "//evil.example/x", "/relative", "ftp://x",
    ] {
        let out = sanitize_outgoing(&format!(r#"<a href="{href}">t</a>"#));

        assert!(!out.contains("href"), "{href} -> {out}");
        assert!(out.contains(">t</a>"));
    }
}

#[test]
fn safe_links_survive_with_rel() {
    let out = sanitize_outgoing(r#"<a href="https://example.com/a?b=1&c=2" target="_blank" onclick="x">t</a>"#);

    assert!(out.contains(r#"href="https://example.com/a?b=1&amp;c=2""#), "{out}");
    assert!(out.contains("noopener noreferrer"));
    assert!(!out.contains("target") && !out.contains("onclick"));
    assert!(sanitize_outgoing(r#"<a href="mailto:a@example.com">m</a>"#).contains("mailto:a@example.com"));
}

#[test]
fn style_keeps_only_the_allow_list() {
    let out = sanitize_outgoing(
        r#"<span style="color: #ff0000; background-color: rgb(1,2,3); font-family: 'Times New Roman', serif; font-size: 14px; text-align: center; margin-left: 40px; position: fixed; width: 100%">x</span>"#,
    );

    for ok in ["color: #ff0000", "background-color: rgb(1,2,3)", "font-size: 14px", "text-align: center", "margin-left: 40px", "Times New Roman"] {
        assert!(out.contains(ok), "{ok} missing in {out}");
    }
    assert!(!out.contains("position") && !out.contains("width"));
}

#[test]
fn style_rejects_css_urls_and_expressions() {
    for style in [
        "background-color: url(http://x/a.png)", "color: expression(alert(1))", "background: url(http://x)", "font-family: a, url(x)",
        "color: red; background-color: url('http://x')", "margin-left: calc(1px)", "color: \\72 ed", "background-image: url(x)",
        "color: red /* url(x) */ ; behavior: url(x)",
    ] {
        let out = sanitize_outgoing(&format!(r#"<p style="{style}">x</p>"#));

        assert!(!out.contains("url") && !out.contains("expression") && !out.contains("behavior") && !out.contains('\\'), "{style} -> {out}");
    }
}

#[test]
fn font_tag_attributes_are_validated() {
    let ok = sanitize_outgoing(r##"<font color="#00ff00" face="Arial" size="4">x</font>"##);
    let bad = sanitize_outgoing(r#"<font color="red;x" face="a&quot;b" size="99">x</font>"#);

    assert!(ok.contains(r##"color="#00ff00""##) && ok.contains(r#"face="Arial""#) && ok.contains(r#"size="4""#));
    assert_eq!(bad, "<font>x</font>");
}

#[test]
fn comments_and_cdata_vanish() {
    let out = sanitize_outgoing("a<!-- <script>x</script> -->b<![CDATA[<img src=x>]]>c");

    // NOTE: the CDATA tail is left as harmless escaped text.
    assert!(out.starts_with("ab") && !out.contains(['<', '>']) && !out.contains("script"), "{out}");
}

#[test]
fn link_checker_directly() {
    assert!(is_safe_link("http://example.com") && is_safe_link("HTTPS://example.com/x") && is_safe_link("mailto:a@example.com"));
    for bad in ["", "mailto:", "javascript:1", "http://", "https://exa mple.com", "http://a.com\r\nX: y", "http://a.com/\"onmouseover=x", "example.com", "http:evil.com"] {
        assert!(!is_safe_link(bad), "{bad:?}");
    }
}
