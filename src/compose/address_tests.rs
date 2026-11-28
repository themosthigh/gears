use super::*;
use fake::faker::internet::en::SafeEmail;
use fake::faker::name::en::Name;
use fake::Fake;

pub fn generate_sample_addresses(count: usize) -> Vec<Address> {
    (0..count)
        .map(|_| {
            let name: String = Name().fake();
            Address::new(&name.replace(['\'', '"'], ""), &SafeEmail().fake::<String>())
        })
        .collect()
}

#[test]
fn parses_all_separators() {
    let a = generate_sample_addresses(4);
    let text = format!("{}, {}; {}\n{}", a[0].email, a[1].email, a[2].email, a[3].email);

    let parsed = parse_list(&text);

    assert_eq!(parsed.iter().map(|p| &p.email).collect::<Vec<_>>(), a.iter().map(|p| &p.email).collect::<Vec<_>>());
}

#[test]
fn parses_named_and_quoted_entries() {
    let p = parse_list(r#""Doe, Jane" <jane@example.com>, Bob <bob@example.com>; <c@example.com>"#);

    assert_eq!(p.len(), 3);
    assert_eq!((p[0].name.as_str(), p[0].email.as_str()), ("Doe, Jane", "jane@example.com"));
    assert_eq!(p[1].name, "Bob");
    assert_eq!((p[2].name.as_str(), p[2].email.as_str()), ("", "c@example.com"));
}

#[test]
fn quoted_semicolon_and_escapes_survive() {
    let p = parse_list(r#""A; \"B\"" <a@example.com>"#);

    assert_eq!(p.len(), 1);
    assert_eq!(p[0].name, r#"A; "B""#);
    assert_eq!(p[0].display(), r#""A; \"B\"" <a@example.com>"#);
}

#[test]
fn empty_pieces_are_skipped() {
    assert!(parse_list(" , ;\n\r ").is_empty());
}

#[test]
fn crlf_injection_becomes_separate_invalid_entries() {
    let p = parse_list("a@example.com\r\nBcc: evil@example.com");

    assert_eq!(p.len(), 2);
    assert!(p[0].is_valid());
    assert!(!p[1].is_valid());
}

#[test]
fn crlf_inside_quotes_or_brackets_cannot_survive() {
    for text in ["\"x\r\nBcc: e@example.com\" <a@example.com>", "N <a@example.com\r\nBcc: e@example.com>"] {
        for a in parse_list(text) {
            assert!(!a.name.contains(['\r', '\n']) && !a.email.contains(['\r', '\n']), "{a:?}");
        }
    }
}

#[test]
fn control_characters_are_stripped_from_names() {
    let a = Address::new("Eve\r\nBcc: x@y.com\0", "e@example.com");

    assert!(!a.name.contains(['\r', '\n', '\0']));
    assert!(!a.display().contains(['\r', '\n']));
}

#[test]
fn validity_rules() {
    for ok in ["a@b.co", "first.last+tag@sub.example.com", "o'neil@example.org", "a_b@x-y.example.com"] {
        assert!(is_valid(ok), "{ok}");
    }
    for bad in [
        "", "a", "a@", "@b.com", "a@b", "a@@b.com", "a b@c.com", "a@b..com", ".a@b.com", "a.@b.com",
        "a@-b.com", "a@b.com-", "a@b.com\r\n", "a@b.com>", "\"a\"@b.com", "a,b@c.com", "a@b_c.com", "é@b.com",
    ] {
        assert!(!is_valid(bad), "{bad:?}");
    }
    assert!(!is_valid(&format!("{}@b.com", "a".repeat(65))));
    assert!(!is_valid(&format!("a@{}.com", "b".repeat(64))));
}

#[test]
fn dedupe_is_case_insensitive_and_keeps_order_and_names() {
    let list = vec![
        Address::new("", "A@Example.com"),
        Address::new("Bob", "b@example.com"),
        Address::new("Alice", "a@example.com"),
        Address::new("Other", "B@example.com"),
    ];

    let out = dedupe(list);

    assert_eq!(out.len(), 2);
    assert_eq!((out[0].name.as_str(), out[0].email.as_str()), ("Alice", "A@Example.com"));
    assert_eq!(out[1].name, "Bob");
}

#[test]
fn display_round_trips_through_parse() {
    for a in generate_sample_addresses(20) {
        let back = parse_list(&a.display());

        assert_eq!(back, vec![a]);
    }
}
