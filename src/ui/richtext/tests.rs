use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::*;
use crate::compose::command::{Align, Command};
use crate::compose::rich::List;
use crate::compose::rich_html::to_html;
use crate::compose::rich_parse::parse;

/// A buffer wired the way the editor wires it: typing is styled as it lands.
fn editor(html: &str) -> (gtk::TextBuffer, Rc<Session>) {
    let buf = gtk::TextBuffer::new(None);
    install_tags(&buf);
    let session = Rc::new(Session::default());

    let s = session.clone();
    buf.connect_insert_text(move |_, at, text| on_insert(&s, at.offset(), text));
    let s = session.clone();
    buf.connect_changed(move |b| {
        if !s.busy.get() {
            settle(b, &s);
        }
    });

    session.quietly(|| load(&buf, &parse(html)));
    settle(&buf, &session);
    (buf, session)
}

fn html(buf: &gtk::TextBuffer) -> String {
    to_html(&dump(buf))
}

fn caret_to_end(buf: &gtk::TextBuffer) {
    buf.place_cursor(&buf.end_iter());
}

fn select(buf: &gtk::TextBuffer, from: i32, to: i32) {
    buf.select_range(&buf.iter_at_offset(from), &buf.iter_at_offset(to));
}

fn dynamic_tags_are_made_once_and_bad_values_refused() {
    let buf = gtk::TextBuffer::new(None);
    install_tags(&buf);

    let a = tags::named(&buf, "fg:#ff0000").expect("a colour");
    assert_eq!(tags::named(&buf, "fg:#ff0000"), Some(a));
    assert!(tags::named(&buf, "fg:not-a-colour").is_none());
    assert!(tags::named(&buf, "size:0").is_none() && tags::named(&buf, "size:8").is_none());
    assert!(tags::named(&buf, "size:7").is_some());
    assert!(tags::named(&buf, "mystery").is_none());
}

fn a_document_survives_the_buffer() {
    for h in [
        "<p>plain</p>",
        "<p>a <b>b <i>c</i></b> <u>d</u> <s>e</s></p><p><br></p><p>f</p>",
        "<p><span style=\"color: #ff0000; font-size: 24px\">x</span> <a href=\"https://a.io\">y</a></p>",
        "<ul><li>a</li><li>b</li></ul><ol><li>c</li><li>d</li></ol>",
        "<p>mine</p><blockquote><p>old</p><blockquote><p>older</p></blockquote></blockquote>",
        "<p style=\"text-align: center\">mid</p>",
    ] {
        let (buf, _) = editor(h);
        assert_eq!(dump(&buf), parse(h), "{h}");
    }
}

fn list_markers_are_shown_but_never_sent() {
    let (buf, _) = editor("<ol><li>one</li><li>two</li></ol><ul><li>dot</li></ul>");
    let shown = buf.text(&buf.start_iter(), &buf.end_iter(), true);
    assert_eq!(shown, "1. one\n2. two\n\u{2022} dot");
    assert!(!html(&buf).contains("1."));
}

fn bold_on_a_selection() {
    let (buf, s) = editor("<p>hello world</p>");
    select(&buf, 0, 5);
    apply(&buf, &s, &Command::Bold);
    assert_eq!(html(&buf), "<p><b>hello</b> world</p>");

    apply(&buf, &s, &Command::Bold);
    assert_eq!(html(&buf), "<p>hello world</p>");
}

fn formatting_chosen_without_a_selection_lands_on_the_next_text() {
    let (buf, s) = editor("<p>a</p>");
    caret_to_end(&buf);
    apply(&buf, &s, &Command::Bold);
    buf.insert_at_cursor("b");
    apply(&buf, &s, &Command::Bold);
    buf.insert_at_cursor("c");
    assert_eq!(html(&buf), "<p>a<b>b</b>c</p>");
}

fn typing_continues_the_style_before_the_caret() {
    let (buf, _) = editor("<p><b>a</b></p>");
    caret_to_end(&buf);
    buf.insert_at_cursor("b");
    assert_eq!(html(&buf), "<p><b>ab</b></p>");
}

fn a_link_does_not_grow_when_typing_after_it() {
    let (buf, _) = editor("<p><a href=\"https://a.io\">go</a></p>");
    caret_to_end(&buf);
    buf.insert_at_cursor("!");
    assert_eq!(html(&buf), "<p><a href=\"https://a.io\">go</a>!</p>");
}

fn colours_replace_each_other() {
    let (buf, s) = editor("<p>hi</p>");
    select(&buf, 0, 2);
    apply(&buf, &s, &Command::ForeColor("#ff0000".into()));
    apply(&buf, &s, &Command::ForeColor("#0000ff".into()));
    assert!(html(&buf).contains("color: #0000ff") && !html(&buf).contains("#ff0000"));

    apply(&buf, &s, &Command::RemoveFormat);
    assert_eq!(html(&buf), "<p>hi</p>");
}

fn invalid_commands_change_nothing() {
    let (buf, s) = editor("<p>hi</p>");
    select(&buf, 0, 2);
    apply(&buf, &s, &Command::ForeColor("red;background:url(x)".into()));
    apply(&buf, &s, &Command::Link { url: "javascript:alert(1)".into() });
    assert_eq!(html(&buf), "<p>hi</p>");
}

fn lists_toggle_and_number() {
    let (buf, s) = editor("<p>a</p><p>b</p>");
    select(&buf, 0, 3);
    apply(&buf, &s, &Command::OrderedList);
    settle(&buf, &s);
    assert_eq!(buf.text(&buf.start_iter(), &buf.end_iter(), true), "1. a\n2. b");
    assert!(dump(&buf).blocks.iter().all(|b| b.layout.list == List::Number));

    select(&buf, 0, 9);
    apply(&buf, &s, &Command::OrderedList);
    settle(&buf, &s);
    assert_eq!(html(&buf), "<p>a</p><p>b</p>");
}

fn quote_indent_and_align_shape_the_paragraph() {
    let (buf, s) = editor("<p>x</p>");
    buf.place_cursor(&buf.start_iter());
    for c in [Command::Quote, Command::Indent, Command::Align(Align::Right)] {
        apply(&buf, &s, &c);
    }
    let b = &dump(&buf).blocks[0];
    assert_eq!((b.layout.quote, b.layout.indent, b.align), (1, 1, Some(Align::Right)));

    apply(&buf, &s, &Command::Unquote);
    assert_eq!(dump(&buf).blocks[0].layout.quote, 0);
}

fn enter_continues_a_list_and_an_empty_item_ends_it() {
    let (buf, s) = editor("<ul><li>a</li></ul>");
    caret_to_end(&buf);

    assert!(super::keys::enter(&buf, &s));
    buf.insert_at_cursor("b");
    assert_eq!(html(&buf), "<ul><li>a</li><li>b</li></ul>");

    assert!(super::keys::enter(&buf, &s));
    assert!(super::keys::enter(&buf, &s));
    assert_eq!(html(&buf), "<ul><li>a</li><li>b</li></ul><p><br></p>");
}

fn backspace_at_the_start_of_an_item_unlists_it() {
    let (buf, s) = editor("<ul><li>a</li></ul>");
    buf.place_cursor(&buf.iter_at_offset(2));
    assert!(super::keys::backspace(&buf, &s));
    assert_eq!(html(&buf), "<p>a</p>");
}

fn a_new_line_keeps_the_paragraph_shape() {
    let (buf, _) = editor("<blockquote><p>q</p></blockquote>");
    caret_to_end(&buf);
    buf.insert_at_cursor("\nmore");
    assert_eq!(html(&buf), "<blockquote><p>q</p><p>more</p></blockquote>");
}

fn the_quoted_original_folds_and_unfolds_without_losing_text() {
    let (buf, _) = editor("<p>re</p><blockquote><p>old</p></blockquote>");
    let hidden = buf.tag_table().lookup("hidden").expect("tag");

    fold_quote(&buf, true);
    assert!(!buf.iter_at_offset(0).has_tag(&hidden));
    assert!(buf.iter_at_offset(4).has_tag(&hidden));
    assert!(html(&buf).contains("old"));

    fold_quote(&buf, false);
    assert!(!buf.iter_at_offset(4).has_tag(&hidden));
}

fn attrs_follow_the_caret() {
    let (buf, s) = editor("<p>x</p><ul><li><b>y</b></li></ul>");
    buf.place_cursor(&buf.start_iter());
    assert_eq!(attrs(&buf, &s), Default::default());

    caret_to_end(&buf);
    let a = attrs(&buf, &s);
    assert!(a.bold && a.unordered && !a.ordered);
}

/// Every case runs from this one test: the gtk4 bindings pin all GTK use to
/// the thread that first claims it, and the tests would otherwise each get a thread.
/// Every case runs from this one test, as GTK pins itself to one thread.
// NOTE: macOS only lets the process's main thread start GTK, which a test
// thread never is, so there this is run by hand from `main` instead.
#[test]
#[ignore = "needs GTK: cargo test richtext -- --ignored (Linux)"]
fn richtext_cases() {
    gtk::init().expect("GTK");
    let cases: &[(&str, fn())] = &[
        ("dynamic_tags_are_made_once_and_bad_values_refused", dynamic_tags_are_made_once_and_bad_values_refused),
        ("a_document_survives_the_buffer", a_document_survives_the_buffer),
        ("list_markers_are_shown_but_never_sent", list_markers_are_shown_but_never_sent),
        ("bold_on_a_selection", bold_on_a_selection),
        ("formatting_chosen_without_a_selection_lands_on_the_next_text", formatting_chosen_without_a_selection_lands_on_the_next_text),
        ("typing_continues_the_style_before_the_caret", typing_continues_the_style_before_the_caret),
        ("a_link_does_not_grow_when_typing_after_it", a_link_does_not_grow_when_typing_after_it),
        ("colours_replace_each_other", colours_replace_each_other),
        ("invalid_commands_change_nothing", invalid_commands_change_nothing),
        ("lists_toggle_and_number", lists_toggle_and_number),
        ("quote_indent_and_align_shape_the_paragraph", quote_indent_and_align_shape_the_paragraph),
        ("enter_continues_a_list_and_an_empty_item_ends_it", enter_continues_a_list_and_an_empty_item_ends_it),
        ("backspace_at_the_start_of_an_item_unlists_it", backspace_at_the_start_of_an_item_unlists_it),
        ("a_new_line_keeps_the_paragraph_shape", a_new_line_keeps_the_paragraph_shape),
        ("the_quoted_original_folds_and_unfolds_without_losing_text", the_quoted_original_folds_and_unfolds_without_losing_text),
        ("attrs_follow_the_caret", attrs_follow_the_caret),
    ];
    for (name, case) in cases {
        println!("{name}");
        case();
    }
}
