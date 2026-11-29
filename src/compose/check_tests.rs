use super::*;
use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use fake::faker::lorem::en::Sentence;

fn generate_sample_addrs(n: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    while out.len() < n {
        let a: String = SafeEmail().fake();
        if !out.iter().any(|o| o.eq_ignore_ascii_case(&a)) {
            out.push(a);
        }
    }
    out
}

#[test]
fn addresses_of_all_three_fields_are_parsed() {
    let a = generate_sample_addrs(4);
    let got = parse_fields(&format!("{}, Ana <{}>", a[0], a[1]), &a[2], &a[3]).unwrap();
    assert_eq!(got, Parsed { to: vec![a[0].clone(), a[1].clone()], cc: vec![a[2].clone()], bcc: vec![a[3].clone()] });
}

#[test]
fn nobody_to_send_to_is_a_problem() {
    assert_eq!(parse_fields("", "  ", ";,"), Err(Problem::NoRecipient));
}

#[test]
fn one_invalid_address_blocks_even_with_valid_ones() {
    let a = generate_sample_addrs(2);
    let got = parse_fields(&format!("{}, not-an-address", a[0]), &a[1], "");
    assert_eq!(got, Err(Problem::Invalid("not-an-address".into())));
    // Invalid entries in Cc and Bcc count too.
    assert!(matches!(parse_fields(&a[0], "x@", ""), Err(Problem::Invalid(_))));
    assert!(matches!(parse_fields(&a[0], "", "a b@c.de"), Err(Problem::Invalid(_))));
}

#[test]
fn a_bcc_only_message_is_allowed() {
    let a = generate_sample_addrs(1);
    let got = parse_fields("", "", &a[0]).unwrap();
    assert!(got.to.is_empty() && got.bcc == a);
}

#[test]
fn nobody_is_addressed_twice() {
    let a = generate_sample_addrs(2);
    let upper = a[0].to_uppercase();
    let got = parse_fields(&format!("{0}, {0}", a[0]), &format!("{upper}, {}", a[1]), &format!("{}, {}", a[0], a[1])).unwrap();
    assert_eq!(got.to, [a[0].clone()]);
    assert_eq!(got.cc, [a[1].clone()]);
    assert!(got.bcc.is_empty());
}

#[test]
fn a_line_break_in_an_address_field_cannot_smuggle_a_header() {
    let a = generate_sample_addrs(2);
    // The break separates entries, and "Bcc: x" is not an address: refused, never split into a header.
    for sep in ["\r\n", "\n", "\r"] {
        let got = parse_fields(&format!("{}{sep}Bcc: {}", a[0], a[1]), "", "");
        assert!(matches!(got, Err(Problem::Invalid(_))), "{sep:?}: {got:?}");
    }
}

#[test]
fn subjects_become_one_clean_line() {
    assert_eq!(clean_subject("  Hi\r\nBcc: x\t there  "), "Hi Bcc: x there");
    let s: String = Sentence(3..6).fake();
    assert_eq!(clean_subject(&s), s.trim());
}

#[test]
fn the_title_follows_the_subject() {
    assert_eq!(window_title(""), DEFAULT_TITLE);
    assert_eq!(window_title(" \r\n "), DEFAULT_TITLE);
    assert_eq!(window_title("Lunch?"), "Lunch?");
}

#[test]
fn closing_asks_only_when_something_would_be_lost() {
    assert!(!has_content(false, 0, "  "));
    assert!(has_content(true, 0, ""));
    assert!(has_content(false, 1, ""));
    assert!(has_content(false, 0, "Hello"));
}

#[test]
fn the_gate_names_the_first_reason() {
    let ok = parse_fields(&generate_sample_addrs(1)[0], "", "");
    assert_eq!(Gate::of(false, &ok), Gate::Ready);
    assert!(Gate::of(false, &ok).can_send());
    assert_eq!(Gate::of(true, &ok), Gate::Busy);
    assert_eq!(Gate::of(true, &Err(Problem::NoRecipient)), Gate::Busy);
    assert_eq!(Gate::of(false, &Err(Problem::NoRecipient)), Gate::NoRecipient);

    let bad = Gate::of(false, &Err(Problem::Invalid("x@".into())));
    assert!(!bad.can_send());
    assert!(bad.tip().contains("x@"));
    assert_eq!(Gate::Ready.tip(), "Send (Ctrl+Enter)");
}

#[test]
fn a_single_field_can_be_flagged() {
    let a = generate_sample_addrs(1);
    assert!(!has_invalid(""));
    assert!(!has_invalid(&format!("{}, Ana <{}>", a[0], a[0])));
    assert!(has_invalid(&format!("{}, nope", a[0])));
}
