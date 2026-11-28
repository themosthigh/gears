use super::*;
use fake::{Fake, faker::internet::en::SafeEmail};

#[test]
fn hash_is_the_documented_sha256_and_ignores_case_and_space() {
    // Test vector: SHA-256("abc").
    assert_eq!(address_hash("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_eq!(address_hash("  ABC "), address_hash("abc"));
}

#[test]
fn url_has_hash_size_and_404_default() {
    let email: String = SafeEmail().fake();
    let url = avatar_url(&email.to_uppercase());

    assert_eq!(url.scheme(), "https");
    assert_eq!(url.host_str(), Some("gravatar.com"));
    assert_eq!(url.path(), format!("/avatar/{}", address_hash(&email)));
    assert_eq!(url.query(), Some("s=96&d=404"));
    assert!(!url.as_str().contains(&email));
}

#[test]
fn only_mailbox_like_addresses_are_asked() {
    assert!(worth_asking("ana@example.io"));
    assert!(!worth_asking(""));
    assert!(!worth_asking("ana"));
    assert!(!worth_asking("@example.io"));
    assert!(!worth_asking("ana@localhost"));
    assert!(!worth_asking("a b@example.io"));
}

#[test]
fn misses_expire_after_a_week() {
    let mut misses = Misses::default();
    let email: String = SafeEmail().fake();
    misses.record(&email, 1_000);

    assert!(misses.is_missing(&email.to_uppercase(), 1_000 + MISS_TTL_SECS - 1));
    assert!(!misses.is_missing(&email, 1_000 + MISS_TTL_SECS));
    assert!(!misses.is_missing("other@example.io", 1_001));

    // Recording later drops expired entries.
    misses.record("new@example.io", 1_000 + MISS_TTL_SECS + 5);
    assert_eq!(misses.entries.len(), 1);
}
