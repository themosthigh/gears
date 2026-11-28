use super::*;
use crate::compose::address::tests::generate_sample_addresses;

#[test]
fn add_dedupes_within_a_field_only() {
    let a = generate_sample_addresses(1).remove(0);
    let mut set = RecipientSet::default();

    assert!(set.add(Field::To, a.clone()));
    assert!(!set.add(Field::To, Address::new("", &a.email.to_uppercase())));
    assert!(set.add(Field::Cc, a));
}

#[test]
fn add_text_reports_new_entries() {
    let mut set = RecipientSet::default();

    assert_eq!(set.add_text(Field::To, "a@example.com, b@example.com; A@example.com"), 2);
    assert_eq!(set.to.len(), 2);
}

#[test]
fn remove_and_move() {
    let a = generate_sample_addresses(2);
    let mut set = RecipientSet::default();
    set.add(Field::To, a[0].clone());
    set.add(Field::To, a[1].clone());

    assert!(set.move_to(Field::To, Field::Bcc, &a[0].email.to_uppercase()));
    assert_eq!(set.bcc, vec![a[0].clone()]);
    assert_eq!(set.to, vec![a[1].clone()]);
    assert!(!set.move_to(Field::To, Field::To, &a[1].email));
    assert!(!set.move_to(Field::Cc, Field::To, &a[1].email));
    assert!(set.remove(Field::To, &a[1].email));
    assert!(!set.remove(Field::To, &a[1].email));
}

#[test]
fn move_onto_existing_does_not_duplicate() {
    let mut set = RecipientSet::default();
    set.add_text(Field::To, "a@example.com");
    set.add_text(Field::Cc, "a@example.com");

    assert!(set.move_to(Field::To, Field::Cc, "a@example.com"));
    assert!(set.to.is_empty());
    assert_eq!(set.cc.len(), 1);
}

#[test]
fn invalid_entries_are_kept_and_block_sending() {
    let mut set = RecipientSet::default();
    set.add_text(Field::To, "ok@example.com, not-an-address");

    assert!(set.has_recipient());
    assert_eq!(set.invalid().len(), 1);
    assert!(!set.can_send());

    set.remove(Field::To, "not-an-address");
    assert!(set.can_send());
}

#[test]
fn empty_and_invalid_only_sets_have_no_recipient() {
    let mut set = RecipientSet::default();
    assert!(!set.has_recipient() && !set.can_send());

    set.add_text(Field::Cc, "nope");
    assert!(!set.has_recipient());
}

#[test]
fn bcc_only_can_send() {
    let mut set = RecipientSet::default();
    set.add_text(Field::Bcc, "hidden@example.com");

    assert!(set.can_send());
}
