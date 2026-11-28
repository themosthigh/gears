// DUMMY
//! Store opening: version stamp, permissions, rebuilds.

use std::os::unix::fs::PermissionsExt;

use super::paths;
use super::{FORMAT_VERSION, Store};

const EMAIL: &str = "faker@example.com";

#[tokio::test]
async fn a_fresh_open_stamps_the_version_and_locks_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let sub = dir.path().join("cache");
    let path = paths::db_path(&sub, EMAIL);

    let store = Store::open(&path, EMAIL).await.unwrap();
    assert_eq!(store.pragma("PRAGMA user_version").await.unwrap(), i64::from(FORMAT_VERSION));

    let file = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    let folder = std::fs::metadata(&sub).unwrap().permissions().mode() & 0o777;
    assert_eq!((file, folder), (0o600, 0o700));
}

#[tokio::test]
async fn a_database_of_another_account_is_rebuilt() {
    let dir = tempfile::tempdir().unwrap();
    let path = paths::db_path(dir.path(), EMAIL);

    drop(Store::open(&path, "someone.else@example.com").await.unwrap());
    let store = Store::open(&path, EMAIL).await.unwrap();

    let owner = toasty::sql::query("SELECT value FROM meta WHERE key = 'email'").exec(&mut store.db()).await.unwrap();
    assert!(format!("{owner:?}").contains(EMAIL));
}

#[tokio::test]
async fn another_format_version_is_rebuilt() {
    let dir = tempfile::tempdir().unwrap();
    let path = paths::db_path(dir.path(), EMAIL);

    let store = Store::open(&path, EMAIL).await.unwrap();
    toasty::sql::statement("PRAGMA user_version = 99").exec(&mut store.db()).await.unwrap();
    drop(store);

    let store = Store::open(&path, EMAIL).await.unwrap();
    assert_eq!(store.pragma("PRAGMA user_version").await.unwrap(), i64::from(FORMAT_VERSION));
}

#[tokio::test]
async fn reopening_keeps_the_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = paths::db_path(dir.path(), EMAIL);

    let store = Store::open(&path, EMAIL).await.unwrap();
    toasty::sql::statement("INSERT INTO meta (key, value) VALUES ('probe', '1')").exec(&mut store.db()).await.unwrap();
    drop(store);

    let store = Store::open(&path, EMAIL).await.unwrap();
    let rows = toasty::sql::query("SELECT value FROM meta WHERE key = 'probe'").exec(&mut store.db()).await.unwrap();
    assert_eq!(rows.len(), 1);
}
