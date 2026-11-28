//! Reading preferences, saved as `<config dir>/gears/reading.json` (same
//! shape as `people/settings.rs`). One process-wide copy is kept in memory,
//! so a change in the Settings dialog applies to the very next click.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::auth::{ensure_private_dir, write_private};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// Opening a message marks it read (on the server too). On by default,
    /// which is how the app always behaved.
    pub mark_read_on_open: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { mark_read_on_open: true }
    }
}

pub fn path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("gears").join("reading.json")
}

/// Missing or unreadable files give the defaults.
pub fn load_from(file: &Path) -> Prefs {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save_to(file: &Path, prefs: &Prefs) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        ensure_private_dir(dir)?;
    }
    write_private(file, &serde_json::to_vec_pretty(prefs).map_err(std::io::Error::other)?)
}

/// 0 = not loaded yet, 1 = off, 2 = on.
static MARK_READ: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Keeps the file writes of one process in order.
static SAVING: AtomicBool = AtomicBool::new(false);

/// Whether opening a message marks it read; read from disk on first use.
pub fn mark_read_on_open() -> bool {
    match MARK_READ.load(Ordering::Relaxed) {
        0 => {
            let on = load_from(&path()).mark_read_on_open;
            MARK_READ.store(if on { 2 } else { 1 }, Ordering::Relaxed);
            on
        }
        n => n == 2,
    }
}

/// Applies at once and saves; a failed save is logged, the choice still holds for this run.
pub fn set_mark_read_on_open(on: bool) {
    MARK_READ.store(if on { 2 } else { 1 }, Ordering::Relaxed);
    // NOTE: only one writer at a time; a racing toggle is rewritten by the next change.
    if SAVING.swap(true, Ordering::AcqRel) {
        return;
    }
    if let Err(e) = save_to(&path(), &Prefs { mark_read_on_open: on }) {
        tracing::warn!(error = %e, "could not save the reading preferences");
    }
    SAVING.store(false, Ordering::Release);
}

#[cfg(test)]
#[path = "prefs_tests.rs"]
mod tests;
