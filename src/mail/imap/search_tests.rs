// DUMMY
use super::*;

fn q(filter: Filter, text: &str) -> MailQuery {
    MailQuery { filter, text: text.into() }
}

#[test]
fn builds_each_filter() {
    let raw = TextMode::GmailRaw;
    assert_eq!(criteria(&[], &q(Filter::All, ""), raw), "ALL");
    assert_eq!(criteria(&[], &q(Filter::Read, ""), raw), "SEEN");
    assert_eq!(criteria(&[], &q(Filter::Unread, ""), raw), "UNSEEN");
    assert_eq!(criteria(&[], &q(Filter::Starred, ""), raw), "FLAGGED");
}

#[test]
fn filters_compose_with_the_view_and_the_search() {
    let view = vec!["SINCE 28-Nov-2026".to_string()];
    let c = criteria(&view, &q(Filter::Unread, "from:ana"), TextMode::GmailRaw);
    assert_eq!(c, "SINCE 28-Nov-2026 UNSEEN X-GM-RAW \"from:ana\"");

    // Blank search text is no search.
    assert_eq!(criteria(&view, &q(Filter::All, "   "), TextMode::GmailRaw), "SINCE 28-Nov-2026");
}

#[test]
fn gmail_operators_pass_through_as_one_string() {
    let c = criteria(&[], &q(Filter::All, "has:attachment after:2026/01/01 label:work"), TextMode::GmailRaw);
    assert_eq!(c, "X-GM-RAW \"has:attachment after:2026/01/01 label:work\"");
}

#[test]
fn the_fallback_uses_text_and_declares_a_charset_for_utf8() {
    assert_eq!(criteria(&[], &q(Filter::All, "invoice"), TextMode::Text), "TEXT \"invoice\"");
    assert_eq!(criteria(&[], &q(Filter::All, "café"), TextMode::Text), "CHARSET UTF-8 TEXT \"café\"");
}

#[test]
fn quotes_and_backslashes_are_escaped() {
    assert_eq!(quote(r#"say "hi""#), r#""say \"hi\"""#);
    assert_eq!(quote(r"a\b"), r#""a\\b""#);
    // A quote right after a backslash must not close the string early.
    assert_eq!(quote(r#"\""#), r#""\\\"""#);
}

#[test]
fn line_breaks_cannot_start_another_command() {
    let evil = "x\r\nA1 STORE 1:* +FLAGS (\\Deleted)\r\n";
    let c = criteria(&[], &q(Filter::All, evil), TextMode::GmailRaw);

    assert!(!c.contains('\r') && !c.contains('\n'));
    // Everything the user typed stays inside the one quoted string.
    assert!(c.starts_with("X-GM-RAW \"x ") && c.ends_with("\""));
    assert_eq!(c.matches('"').count() - c.matches("\\\"").count(), 2);
}

#[test]
fn an_injected_quote_stays_inside_the_string() {
    let c = criteria(&[], &q(Filter::All, "\" OR ALL \""), TextMode::GmailRaw);
    assert_eq!(c, "X-GM-RAW \"\\\" OR ALL \\\"\"");
}
