// DUMMY
//! Where the cache files of an account live.

use std::path::{Path, PathBuf};

use crate::auth;

/// `<data dir>/cache`, mode 0700 (created on first use by the store).
pub fn cache_dir() -> PathBuf {
    auth::data_dir().join("cache")
}

/// The database file of one account. The name is a hash tag of the email, so
/// the address itself never shows up in a directory listing.
pub fn db_path(dir: &Path, email: &str) -> PathBuf {
    dir.join(format!("{}.sqlite3", auth::file_tag(email)))
}

/// The files SQLite may keep next to the database (write-ahead log and
/// shared-memory index in WAL mode, a rollback journal otherwise).
pub fn sidecars(db: &Path) -> [PathBuf; 4] {
    let with = |suffix: &str| {
        let mut s = db.as_os_str().to_owned();
        s.push(suffix);
        PathBuf::from(s)
    };
    [db.to_path_buf(), with("-wal"), with("-shm"), with("-journal")]
}

/// Deletes the database and its side files. Missing files are fine.
pub fn remove_files(db: &Path) -> std::io::Result<()> {
    for f in sidecars(db) {
        match std::fs::remove_file(&f) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
