//! Reading preferences, saved as `<config dir>/gears/reading.json` (same
//! shape as `people/settings.rs`). One process-wide copy is kept in memory,
//! so a change in the Settings dialog applies to the very next click.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::auth::{ensure_private_dir, write_private};

/// How a message body is painted when the app is dark (see `ui::reader::dark`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyTheme {
    /// Plain mail follows the theme, simple colours are adapted, heavily
    /// designed mail stays on white paper.
    #[default]
    Adapt,
    /// Every message as authored, on white.
    OriginalOnWhite,
    /// Every message on the dark theme, adapting even designed mail.
    FollowTheme,
}

/// The app-wide colour scheme (Settings > Appearance).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    /// Follow the desktop's light / dark preference.
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub appearance: Appearance,
    /// Default look of message bodies in dark mode.
    pub body_theme: BodyTheme,
    /// Opening a message marks it read (on the server too). On by default,
    /// which is how the app always behaved.
    pub mark_read_on_open: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { mark_read_on_open: true, body_theme: BodyTheme::default(), appearance: Appearance::default() }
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
    save_current();
}

/// Writes both settings as they are in memory now, then lets the next writer in.
fn save_current() {
    let prefs = Prefs { mark_read_on_open: mark_read_on_open(), body_theme: body_theme(), appearance: appearance() };
    if let Err(e) = save_to(&path(), &prefs) {
        tracing::warn!(error = %e, "could not save the reading preferences");
    }
    SAVING.store(false, Ordering::Release);
}

/// 0 = not loaded yet, then 1 + the variant's index in [`BODY_THEMES`].
static BODY_THEME: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Order of the choices in the Settings dialog.
pub const BODY_THEMES: [BodyTheme; 3] = [BodyTheme::Adapt, BodyTheme::OriginalOnWhite, BodyTheme::FollowTheme];

/// The default look of message bodies in dark mode; read from disk on first use.
pub fn body_theme() -> BodyTheme {
    let at = |n: u8| BODY_THEMES.get(usize::from(n.saturating_sub(1))).copied();
    match at(BODY_THEME.load(Ordering::Relaxed)) {
        Some(t) => t,
        None => {
            let t = load_from(&path()).body_theme;
            let n = BODY_THEMES.iter().position(|b| *b == t).map_or(1, |i| i as u8 + 1);
            BODY_THEME.store(n, Ordering::Relaxed);
            t
        }
    }
}

/// 0 = not loaded yet, then 1 + the index in [`APPEARANCES`].
static APPEARANCE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Order of the choices in the Settings dialog.
pub const APPEARANCES: [Appearance; 3] = [Appearance::System, Appearance::Light, Appearance::Dark];

/// The saved colour scheme; read from disk on first use.
pub fn appearance() -> Appearance {
    match APPEARANCES.get(usize::from(APPEARANCE.load(Ordering::Relaxed).saturating_sub(1))) {
        Some(a) => *a,
        None => {
            let a = load_from(&path()).appearance;
            APPEARANCE.store(APPEARANCES.iter().position(|x| *x == a).map_or(1, |i| i as u8 + 1), Ordering::Relaxed);
            a
        }
    }
}

/// Remembers and saves the choice; the caller applies it (see `ui::appearance`).
pub fn set_appearance(a: Appearance) {
    APPEARANCE.store(APPEARANCES.iter().position(|x| *x == a).map_or(1, |i| i as u8 + 1), Ordering::Relaxed);
    if !SAVING.swap(true, Ordering::AcqRel) {
        save_current();
    }
}

/// Applies at once (to messages opened from now on) and saves.
pub fn set_body_theme(t: BodyTheme) {
    let n = BODY_THEMES.iter().position(|b| *b == t).map_or(1, |i| i as u8 + 1);
    BODY_THEME.store(n, Ordering::Relaxed);
    if !SAVING.swap(true, Ordering::AcqRel) {
        save_current();
    }
}

#[cfg(test)]
#[path = "prefs_tests.rs"]
mod tests;
