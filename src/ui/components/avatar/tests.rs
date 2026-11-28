use std::collections::HashMap;

use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use fake::faker::name::en::Name;

use super::identity::{compose, parse};
use super::photos::find;
use super::{resolve_in, Size};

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

fn generate_sample_person() -> (String, String) {
    (Name().fake(), SafeEmail().fake())
}

/// Accounts as the registry holds them: lowercase address -> photo stand-in.
fn generate_sample_accounts(count: u8) -> HashMap<String, u8> {
    (0..count).map(|i| (SafeEmail().fake::<String>().to_lowercase(), i)).collect()
}

#[test]
fn own_account_matches_in_any_case_and_spelling() {
    let accounts = generate_sample_accounts(3);
    let (email, photo) = accounts.iter().next().map(|(k, v)| (k.clone(), *v)).unwrap();
    let own = |a: &str| find(&accounts, a);

    for who in [email.clone(), email.to_uppercase(), format!("Someone <{}>", email.to_uppercase())] {
        assert_eq!(resolve_in(&who, own).photo, Some(photo), "{who}");
    }
}

#[test]
fn name_and_address_form_parses_like_the_parts() {
    let (name, addr) = generate_sample_person();
    let joined = resolve_in::<u8>(&compose(&name, &addr), |_| None);

    assert_eq!(joined.colour, resolve_in::<u8>(&addr, |_| None).colour);
    assert_eq!(joined.initials, parse(&name).initials());
    assert_eq!(compose(&addr, &addr), addr);
    assert_eq!(compose(&name, ""), name);
}

#[test]
fn unknown_senders_get_initials_and_no_photo() {
    let accounts = generate_sample_accounts(2);
    let (name, addr) = generate_sample_person();
    let r = resolve_in(&compose(&name, &addr), |a| find(&accounts, a));

    assert!(!r.initials.is_empty());
    assert_eq!(r.photo, None);
    assert!((1..=14).contains(&r.colour));
}

#[test]
fn blank_identity_has_no_initials_and_never_matches() {
    let accounts: HashMap<String, u8> = HashMap::from([(String::new(), 1)]);
    let r = resolve_in("", |a| find(&accounts, a));

    assert_eq!(r.initials, "");
    assert_eq!(r.photo, None);
}

#[test]
fn sizes_map_to_pixels() {
    assert_eq!(Size::Header.pixels(), 28);
    assert_eq!(Size::Row.pixels(), 28);
    assert_eq!(Size::Card.pixels(), 32);
}

#[test]
fn own_account_photo_wins_over_a_found_one() {
    use super::photos::pick;

    assert_eq!(pick(Some(1), Some(2)), Some(1));
    assert_eq!(pick(None, Some(2)), Some(2));
    assert_eq!(pick::<u8>(None, None), None);
}
