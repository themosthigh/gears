use super::*;

fn texts(d: &Doc) -> Vec<String> {
    d.blocks.iter().map(|b| b.text()).collect()
}

#[test]
fn paragraphs_and_line_breaks_are_lines() {
    let d = parse("<p>one</p><p>two<br>three</p><div>four</div>");
    assert_eq!(texts(&d), ["one", "two", "three", "four"]);
}

#[test]
fn an_empty_paragraph_is_one_empty_line() {
    assert_eq!(texts(&parse("<p><br></p>")), [""]);
    assert_eq!(texts(&parse("")), [""]);
    assert_eq!(texts(&parse("<p>a<br><br>b</p>")), ["a", "", "b"]);
}

#[test]
fn formatting_becomes_run_styles() {
    let d = parse("<p>a <b>b<i>c</i></b> <a href=\"https://a.io\">d</a></p>");
    let runs = &d.blocks[0].runs;
    assert_eq!(runs.len(), 5);
    assert!(runs[1].style.bold && !runs[1].style.italic);
    assert!(runs[2].style.bold && runs[2].style.italic);
    assert_eq!(runs[4].style.link.as_deref(), Some("https://a.io"));
}

#[test]
fn unsafe_links_are_dropped_but_their_text_stays() {
    let d = parse("<a href=\"javascript:alert(1)\">x</a>");
    assert_eq!(d.blocks[0].runs[0].style.link, None);
    assert_eq!(texts(&d), ["x"]);
}

#[test]
fn span_styles_and_font_tags() {
    let d = parse("<span style=\"color: #ff0000; background-color: yellow; font-size: 24px\">a</span><font size=\"5\" face=\"Mono\">b</font>");
    let r = &d.blocks[0].runs;
    assert_eq!((r[0].style.fg.as_deref(), r[0].style.bg.as_deref(), r[0].style.size), (Some("#ff0000"), Some("yellow"), Some(5)));
    assert_eq!((r[1].style.size, r[1].style.font.as_deref()), (Some(5), Some("Mono")));
}

#[test]
fn lists_quotes_alignment_and_indent() {
    let d = parse("<ul><li>a</li><ol><li>b</li></ol></ul><blockquote><p>q</p><blockquote>r</blockquote></blockquote><p style=\"text-align: center; margin-left: 48px\">c</p>");
    let l: Vec<_> = d.blocks.iter().map(|b| (b.layout.list, b.layout.quote, b.layout.indent, b.align)).collect();
    assert_eq!(l[0], (List::Bullet, 0, 0, None));
    assert_eq!(l[1], (List::Number, 0, 1, None));
    assert_eq!(l[2], (List::None, 1, 0, None));
    assert_eq!(l[3], (List::None, 2, 0, None));
    assert_eq!(l[4], (List::None, 0, 2, Some(Align::Center)));
}

#[test]
fn whitespace_between_blocks_is_ignored() {
    assert_eq!(texts(&parse("<p>a</p>\n  <p>b  \n c</p>\n")), ["a", "b c"]);
}

#[test]
fn a_trailing_quote_is_found() {
    let d = parse("<p>hi</p><blockquote><p>old</p></blockquote>");
    assert_eq!(d.trailing_quote_start(), Some(1));
    assert!(d.has_own_text());
    assert!(!parse("<p><br></p><blockquote>x</blockquote>").has_own_text());
}
