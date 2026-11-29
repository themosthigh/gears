use super::*;

#[test]
fn an_unchanged_retry_keeps_its_id_and_an_edit_gets_a_new_one() {
    let mut slot = StableId::default();
    let a = fingerprint(&["to@x.io", "hello"]);

    assert_eq!(slot.get(a, || "one@mail.test".into()), "one@mail.test");
    assert_eq!(slot.get(a, || "two@mail.test".into()), "one@mail.test");
    assert_eq!(slot.get(fingerprint(&["to@x.io", "hello!"]), || "three@mail.test".into()), "three@mail.test");
}

#[test]
fn a_delivered_message_frees_the_slot() {
    let mut slot = StableId::default();
    let a = fingerprint(&["x"]);
    slot.get(a, || "one@mail.test".into());
    slot.clear();
    assert_eq!(slot.get(a, || "two@mail.test".into()), "two@mail.test");
}

#[test]
fn the_fingerprint_does_not_confuse_where_a_part_ends() {
    assert_ne!(fingerprint(&["ab", "c"]), fingerprint(&["a", "bc"]));
    assert_eq!(fingerprint(&["ab", "c"]), fingerprint(&["ab", "c"]));
}
