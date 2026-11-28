// DUMMY
//! Hub: lazy stores, wipes and the orphan sweep.

use fake::Fake;
use fake::faker::internet::en::SafeEmail;

use super::hub::CacheHub;
use super::paths;
use crate::auth::Account;

fn acct() -> Account {
    Account { email: SafeEmail().fake(), name: None }
}

fn files(dir: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
    v.sort();
    v
}

#[tokio::test]
async fn a_store_is_opened_once_and_wipe_leaves_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let hub = CacheHub::new(dir.path().join("cache"));
    let a = acct();

    let first = hub.store(&a).await.unwrap();
    let again = hub.store(&a).await.unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &again));
    assert!(paths::db_path(&dir.path().join("cache"), &a.email).exists());

    drop((first, again));
    hub.wipe(&a).await.unwrap();
    assert!(files(&dir.path().join("cache")).is_empty(), "database, -wal and -shm are gone");

    // A wiped account starts again from nothing.
    assert!(hub.store(&a).await.unwrap().state("INBOX").await.unwrap().is_none());
}

#[tokio::test]
async fn orphans_are_swept_and_foreign_files_are_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("cache");
    let hub = CacheHub::new(cache.clone());
    let (keep, gone) = (acct(), acct());

    drop(hub.store(&keep).await.unwrap());
    drop(hub.store(&gone).await.unwrap());
    std::fs::write(cache.join("notes.txt"), "x").unwrap();

    let removed = hub.sweep_orphans(std::slice::from_ref(&keep)).await.unwrap();

    assert_eq!(removed, 1);
    assert!(paths::db_path(&cache, &keep.email).exists());
    assert!(!paths::db_path(&cache, &gone.email).exists());
    assert!(cache.join("notes.txt").exists());
}

#[tokio::test]
async fn clear_all_removes_every_account() {
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("cache");
    let hub = CacheHub::new(cache.clone());
    for _ in 0..2 {
        drop(hub.store(&acct()).await.unwrap());
    }
    hub.clear_all().await.unwrap();
    assert!(files(&cache).is_empty());
}
