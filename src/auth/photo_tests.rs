use super::*;
use crate::net::image::MAX_BYTES;
use std::time::Duration;
use fake::{Fake, faker::internet::en::SafeEmail};
use std::time::SystemTime;

/// A tiny but valid-looking PNG header followed by filler.
fn generate_sample_png(extra: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend(std::iter::repeat_n(7u8, extra));
    bytes
}

fn generate_sample_emails(count: usize) -> Vec<String> {
    (0..count).map(|_| SafeEmail().fake()).collect()
}

#[test]
fn saved_photos_are_keyed_by_account_and_removable() {
    let dir = tempfile::tempdir().unwrap();
    let emails = generate_sample_emails(2);

    cache::write(dir.path(), &emails[0], &generate_sample_png(1)).unwrap();
    cache::write(dir.path(), &emails[1], &generate_sample_png(2)).unwrap();

    let first = cache::read(dir.path(), &emails[0]).unwrap();
    assert!(first.fresh);
    assert_eq!(first.bytes.len(), 9);
    assert_eq!(cache::read(dir.path(), &emails[1]).unwrap().bytes.len(), 10);

    cache::remove(dir.path(), &emails[0]);
    assert!(cache::read(dir.path(), &emails[0]).is_none());
    assert!(cache::read(dir.path(), &emails[1]).is_some());
}

#[test]
fn saved_junk_and_oversized_files_are_ignored() {
    let dir = tempfile::tempdir().unwrap();
    let email = generate_sample_emails(1).remove(0);

    cache::write(dir.path(), &email, b"<html>not an image</html>").unwrap();
    assert!(cache::read(dir.path(), &email).is_none());

    cache::write(dir.path(), &email, &generate_sample_png(MAX_BYTES)).unwrap();
    assert!(cache::read(dir.path(), &email).is_none());
}

#[test]
fn old_photos_are_stale_but_still_returned() {
    let dir = tempfile::tempdir().unwrap();
    let email = generate_sample_emails(1).remove(0);
    cache::write(dir.path(), &email, &generate_sample_png(3)).unwrap();

    let file = dir.path().join(format!("{}.img", super::super::file_tag(&email)));
    let old = SystemTime::now() - cache::FRESH_FOR - Duration::from_secs(60);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(old).unwrap();

    let saved = cache::read(dir.path(), &email).unwrap();
    assert!(!saved.fresh);
}
