//! The two avatar switches, saved as `<config dir>/gears/settings.json`.
//!
//! Both default to off: nothing is read from Google contacts and nothing is
//! sent to a third party until the user opts in.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::auth::{ensure_private_dir, write_private};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Photos of people from the user's Google contacts (needs its own consent).
    pub contact_photos: bool,

    /// Ask Gravatar for senders without a contact photo. Tells that server
    /// which addresses are being read, hence opt-in.
    pub gravatar: bool,
}

pub fn path() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("gears").join("settings.json")
}

/// Missing or unreadable files give the defaults (both off).
pub fn load_from(file: &Path) -> Settings {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save_to(file: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        ensure_private_dir(dir)?;
    }

    write_private(file, &serde_json::to_vec_pretty(settings).map_err(std::io::Error::other)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_switches_default_to_off() {
        assert_eq!(Settings::default(), Settings { contact_photos: false, gravatar: false });

        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load_from(&dir.path().join("none.json")), Settings::default());

        std::fs::write(dir.path().join("bad.json"), "{not json").unwrap();
        assert_eq!(load_from(&dir.path().join("bad.json")), Settings::default());

        std::fs::write(dir.path().join("empty.json"), "{}").unwrap();
        assert_eq!(load_from(&dir.path().join("empty.json")), Settings::default());
    }

    #[test]
    fn saved_settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("gears").join("settings.json");
        let on = Settings { contact_photos: true, gravatar: false };

        save_to(&file, &on).unwrap();
        assert_eq!(load_from(&file), on);
    }
}
