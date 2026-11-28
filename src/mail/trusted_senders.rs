//! Senders whose remote images load without asking ("Always for this
//! sender"). A plain text file, one lower-case address per line.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub struct TrustedSenders {
    path: PathBuf,
    set: HashSet<String>,
}

fn normal(addr: &str) -> String {
    addr.trim().to_ascii_lowercase()
}

impl TrustedSenders {
    /// Reads the file; a missing or unreadable one means nobody is trusted.
    pub fn open(path: &Path) -> Self {
        let set = fs::read_to_string(path).map(|t| t.lines().map(normal).filter(|l| !l.is_empty()).collect()).unwrap_or_default();
        Self { path: path.to_path_buf(), set }
    }

    /// The per-user file next to the other Gears data.
    pub fn standard() -> Self {
        Self::open(&crate::auth::data_dir().join("trusted_senders.txt"))
    }

    pub fn contains(&self, addr: &str) -> bool {
        !addr.trim().is_empty() && self.set.contains(&normal(addr))
    }

    /// Trusts `addr` from now on and saves the list.
    pub fn add(&mut self, addr: &str) -> io::Result<()> {
        let addr = normal(addr);
        if addr.is_empty() || !self.set.insert(addr) {
            return Ok(());
        }

        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut sorted: Vec<&String> = self.set.iter().collect();
        sorted.sort();
        let text: String = sorted.iter().map(|a| format!("{a}\n")).collect();

        // NOTE: write then rename, so a crash never leaves a half-written list.
        let tmp = self.path.with_extension("tmp");
        let mut f = fs::File::create(&tmp)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        fs::rename(tmp, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use fake::Fake;
    use fake::faker::internet::en::SafeEmail;

    use super::*;

    #[test]
    fn trust_survives_a_restart_and_ignores_case() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deep/trusted.txt");
        let addr: String = SafeEmail().fake();

        let mut t = TrustedSenders::open(&path);
        assert!(!t.contains(&addr));
        t.add(&addr.to_uppercase()).unwrap();
        assert!(t.contains(&addr));

        let again = TrustedSenders::open(&path);
        assert!(again.contains(&addr) && again.contains(&addr.to_uppercase()));
    }

    #[test]
    fn empty_addresses_are_never_trusted() {
        let dir = tempfile::tempdir().unwrap();
        let mut t = TrustedSenders::open(&dir.path().join("t.txt"));
        t.add("  ").unwrap();
        assert!(!t.contains("") && !t.contains(" "));
        assert!(!dir.path().join("t.txt").exists());
    }
}
