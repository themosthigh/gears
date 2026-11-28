use super::*;
use fake::Fake;

fn generate_sample_colors(count: usize) -> Vec<String> {
    (0..count).map(|_| format!("#{:06x}", (0..0x00ff_ffffu32).fake::<u32>())).collect()
}

#[test]
fn simple_commands_map_to_webkit_names() {
    let table = [
        (Command::Bold, "bold"),
        (Command::Italic, "italic"),
        (Command::Underline, "underline"),
        (Command::Strike, "strikeThrough"),
        (Command::Align(Align::Left), "justifyLeft"),
        (Command::Align(Align::Center), "justifyCenter"),
        (Command::Align(Align::Right), "justifyRight"),
        (Command::Align(Align::Justify), "justifyFull"),
        (Command::OrderedList, "insertOrderedList"),
        (Command::UnorderedList, "insertUnorderedList"),
        (Command::Indent, "indent"),
        (Command::Outdent, "outdent"),
        (Command::RemoveFormat, "removeFormat"),
        (Command::Undo, "undo"),
        (Command::Redo, "redo"),
    ];

    for (cmd, name) in table {
        assert_eq!(cmd.exec(), (name, None));
    }
    assert_eq!(Command::Quote.exec(), ("formatBlock", Some("blockquote".into())));
    // NOTE: observed in WebKit: formatBlock "p" turns a quoted block back into a paragraph.
    assert_eq!(Command::Unquote.exec(), ("formatBlock", Some("p".into())));
}

#[test]
fn arguments_pass_through_when_valid() {
    assert_eq!(Command::FontSize(7).exec(), ("fontSize", Some("7".into())));
    assert_eq!(Command::FontName("Times New Roman".into()).exec(), ("fontName", Some("Times New Roman".into())));
    assert_eq!(Command::BackColor("#fff".into()).exec(), ("hiliteColor", Some("#fff".into())));
    assert_eq!(Command::Link { url: " https://example.com ".into() }.exec(), ("createLink", Some("https://example.com".into())));
    for c in generate_sample_colors(10) {
        assert_eq!(Command::ForeColor(c.clone()).exec(), ("foreColor", Some(c)));
    }
}

#[test]
fn font_size_range_is_enforced() {
    assert_eq!(Command::FontSize(0).exec(), ("", None));
    assert_eq!(Command::FontSize(8).exec(), ("", None));
    assert!(Command::FontSize(1).is_valid());
}

#[test]
fn hostile_arguments_never_reach_the_editor() {
    let bad = [
        Command::ForeColor("red\"); alert(1); (\"".into()),
        Command::BackColor("url(http://x)".into()),
        Command::ForeColor("</font><script>".into()),
        Command::FontName("a'); alert(1); ('".into()),
        Command::FontName("Arial, serif".into()),
        Command::FontName("".into()),
        Command::Link { url: "javascript:alert(1)".into() },
        Command::Link { url: "data:text/html,x".into() },
        Command::Link { url: "https://x.com/\"onclick=x".into() },
        Command::Link { url: "".into() },
    ];

    for cmd in bad {
        assert!(!cmd.is_valid(), "{cmd:?}");
        assert_eq!(cmd.exec(), ("", None), "{cmd:?}");
    }
}

#[test]
fn a_new_link_escapes_its_text_and_checks_its_address() {
    let ok = Command::InsertLink { text: "a <b> & \"c\"".into(), url: "https://example.com/x".into() };
    assert_eq!(ok.exec(), ("insertHTML", Some("<a href=\"https://example.com/x\">a &lt;b&gt; &amp; &quot;c&quot;</a>".into())));

    for bad in [
        Command::InsertLink { text: "x".into(), url: "javascript:alert(1)".into() },
        Command::InsertLink { text: "  ".into(), url: "https://example.com".into() },
        Command::InsertLink { text: "x".into(), url: "https://x.com/\"><script>".into() },
    ] {
        assert_eq!(bad.exec(), ("", None), "{bad:?}");
    }
}
