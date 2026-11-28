//! Where the downloaded people data lives, all under the avatar cache dir
//! (mode 0700 directories, 0600 files):
//!
//! - `contacts-<account tag>.json`: address -> photo URL index of one account
//! - `contacts/<account tag>/<address tag>.img`: that account's contact photos
//! - `gravatar/<address tag>.img` and `gravatar-misses.json`
//!
//! Tags are hashes, so no address shows up in a directory listing, and
//! everything of an account is removed with it.

use std::path::{Path, PathBuf};

use super::contacts::Index;
use super::gravatar::Misses;
use crate::auth::photo_cache;
use crate::auth::{ensure_private_dir, file_tag, write_private};

/// Indexes are a few MiB at most; anything bigger is not ours.
const MAX_FILE: u64 = 32 * 1024 * 1024;

pub fn root() -> PathBuf {
    photo_cache::dir()
}

pub fn contact_photos(root: &Path, account: &str) -> PathBuf {
    root.join("contacts").join(file_tag(account))
}

pub fn gravatar_photos(root: &Path) -> PathBuf {
    root.join("gravatar")
}

fn index_path(root: &Path, account: &str) -> PathBuf {
    root.join(format!("contacts-{}.json", file_tag(account)))
}

fn misses_path(root: &Path) -> PathBuf {
    root.join("gravatar-misses.json")
}

/// Reads a JSON file we wrote; anything odd (missing, huge, broken) is `None`.
fn read_json<T: serde::de::DeserializeOwned>(file: &Path) -> Option<T> {
    if std::fs::metadata(file).ok()?.len() > MAX_FILE {
        return None;
    }

    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

fn write_json<T: serde::Serialize>(root: &Path, file: &Path, value: &T) -> std::io::Result<()> {
    ensure_private_dir(root)?;

    write_private(file, &serde_json::to_vec(value).map_err(std::io::Error::other)?)
}

pub fn read_index(root: &Path, account: &str) -> Option<Index> {
    read_json(&index_path(root, account))
}

pub fn write_index(root: &Path, account: &str, index: &Index) -> std::io::Result<()> {
    write_json(root, &index_path(root, account), index)
}

pub fn read_misses(root: &Path) -> Misses {
    read_json(&misses_path(root)).unwrap_or_default()
}

pub fn write_misses(root: &Path, misses: &Misses) -> std::io::Result<()> {
    write_json(root, &misses_path(root), misses)
}

/// Deletes the index and the photos of one account.
pub fn remove_account(root: &Path, account: &str) {
    let _ = std::fs::remove_file(index_path(root, account));
    let _ = std::fs::remove_dir_all(contact_photos(root, account));
}

/// Deletes everything fetched from Gravatar, misses included.
pub fn remove_gravatar(root: &Path) {
    let _ = std::fs::remove_file(misses_path(root));
    let _ = std::fs::remove_dir_all(gravatar_photos(root));
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
