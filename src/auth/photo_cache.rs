//! Disk copy of the account photos: `<cache dir>/gears/avatars/<tag>.img`.
//!
//! One file per account, named by the same hash tag as its other files, so the
//! address never shows in a directory listing. Mode 0600 in a 0700 directory.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::net::image::{MAX_BYTES, looks_like_image};
use super::{ensure_private_dir, file_tag};
use super::crypto::write_private;

/// A saved photo is used as is for this long before it is fetched again.
pub const FRESH_FOR: Duration = Duration::from_secs(24 * 60 * 60);

pub struct Saved {
    pub bytes: Vec<u8>,
    /// Younger than [`FRESH_FOR`].
    pub fresh: bool,
}

pub fn dir() -> PathBuf {
    dirs::cache_dir().unwrap_or_else(|| PathBuf::from(".")).join("gears").join("avatars")
}

fn path(dir: &Path, email: &str) -> PathBuf {
    dir.join(format!("{}.img", file_tag(email)))
}

/// The saved photo, or `None` when absent, oversized or not an image (a file
/// someone else dropped there is not trusted).
pub fn read(dir: &Path, email: &str) -> Option<Saved> {
    let file = path(dir, email);
    let meta = std::fs::metadata(&file).ok()?;
    if meta.len() > MAX_BYTES as u64 {
        return None;
    }

    let bytes = std::fs::read(&file).ok().filter(|b| looks_like_image(b))?;
    let age = meta.modified().ok().and_then(|m| SystemTime::now().duration_since(m).ok());

    // A modification time in the future counts as stale.
    Some(Saved { bytes, fresh: age.is_some_and(|a| a < FRESH_FOR) })
}

pub fn write(dir: &Path, email: &str, bytes: &[u8]) -> std::io::Result<()> {
    ensure_private_dir(dir)?;
    write_private(&path(dir, email), bytes)
}

/// Missing files are fine.
pub fn remove(dir: &Path, email: &str) {
    let _ = std::fs::remove_file(path(dir, email));
}
