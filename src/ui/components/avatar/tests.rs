use super::identity::parse;

fn initials(raw: &str) -> String {
    parse(raw).initials()
}

#[test]
fn initials_from_names_and_addresses() {
    assert_eq!(initials("Ana Lopez"), "AL");
    assert_eq!(initials("ana"), "A");
    assert_eq!(initials("\"Lopez, Ana\" <ana@x.io>"), "LA");
    assert_eq!(initials("ana.lopez@x.io"), "AL");
    assert_eq!(initials("Ana Maria de Lopez"), "AL");
    assert_eq!(initials("Me"), "M");
}

#[test]
fn initials_handle_blank_and_non_ascii() {
    assert_eq!(initials(""), "");
    assert_eq!(initials("   "), "");
    assert_eq!(initials("<>"), "");
    assert_eq!(initials("élodie ñandú"), "ÉÑ");
    assert_eq!(initials("李 小龍"), "李小");
}

#[test]
fn colour_follows_the_address_not_the_spelling() {
    let a = parse("Ana Lopez <Ana@X.io>").color_index(14);
    assert_eq!(a, parse("ana@x.io").color_index(14));
    assert_eq!(a, parse("A. Lopez <ana@x.io>").color_index(14));
}

#[test]
fn colour_index_stays_in_range() {
    for who in ["", "a", "b@x.io", "李 小龍", "Ana Lopez <a@x.io>"] {
        let n = parse(who).color_index(14);
        assert!((1..=14).contains(&n), "{who:?} -> {n}");
    }
}
