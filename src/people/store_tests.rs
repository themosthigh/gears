use super::*;
use fake::{Fake, faker::internet::en::SafeEmail};
use std::os::unix::fs::PermissionsExt;

#[test]
fn indexes_are_private_per_account_and_removed_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let (a, b): (String, String) = (SafeEmail().fake(), SafeEmail().fake());
    let mut index = Index { fetched_at: 5, ..Default::default() };
    index.photos.insert("x@y.io".into(), "https://h.example/p".into());

    write_index(dir.path(), &a, &index).unwrap();
    write_index(dir.path(), &b, &Index::default()).unwrap();

    let file = index_path(dir.path(), &a);
    assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(read_index(dir.path(), &a), Some(index));

    photo_cache::write(&contact_photos(dir.path(), &a), "x@y.io", b"\x89PNG\r\n\x1a\n").unwrap();
    remove_account(dir.path(), &a);

    assert!(read_index(dir.path(), &a).is_none());
    assert!(!contact_photos(dir.path(), &a).exists());
    assert!(read_index(dir.path(), &b).is_some());
}

#[test]
fn misses_persist_and_gravatar_data_can_be_wiped() {
    let dir = tempfile::tempdir().unwrap();
    let mut misses = Misses::default();
    misses.record("a@x.io", 10);

    write_misses(dir.path(), &misses).unwrap();
    assert_eq!(read_misses(dir.path()), misses);

    photo_cache::write(&gravatar_photos(dir.path()), "a@x.io", b"GIF89a").unwrap();
    remove_gravatar(dir.path());

    assert_eq!(read_misses(dir.path()), Misses::default());
    assert!(!gravatar_photos(dir.path()).exists());
}

#[test]
fn broken_files_read_as_nothing() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(index_path(dir.path(), "a@x.io"), "garbage").unwrap();

    assert!(read_index(dir.path(), "a@x.io").is_none());
}
