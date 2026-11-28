// DUMMY
//! `TokenStorage` backed by the OS keyring, falling back to an encrypted file.
//!
//! Every account owns a separate namespace (keyring user + file name), so
//! removing one account can never touch another one's grant. Inside a
//! namespace all tokens live in one JSON map keyed by the (sorted) scope set.
//! NOTE: tokens are never written in plaintext outside the keyring, and are
//! never logged.

use std::collections::BTreeMap;
use std::path::PathBuf;

use yup_oauth2::storage::{TokenInfo, TokenStorage};

use super::crypto;

const SERVICE: &str = "gears";

/// Namespace of the original single-account build; migrated on first start.
const LEGACY_USER: &str = "google-oauth";
const LEGACY_FILE: &str = "tokens.enc";

/// Namespace for a sign-in whose email is not known yet.
const PENDING_USER: &str = "pending-sign-in";
const PENDING_FILE: &str = "tokens-pending.enc";

type TokenMap = BTreeMap<String, TokenInfo>;

#[derive(Clone)]
pub struct SecureStorage {
    /// Where the token files and `key.bin` live when the keyring is unusable.
    dir: PathBuf,
    /// Tests turn this off so they never touch the developer's real keyring.
    use_keyring: bool,
    /// Keyring user name of this namespace.
    user: String,
    /// Fallback file of this namespace (inside `dir`).
    file: String,
}

/// `$XDG_DATA_HOME/gears` (or the platform equivalent).
pub fn data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("gears")
}

/// Order-independent key for a scope set.
pub(super) fn scope_key(scopes: &[&str]) -> String {
    let mut s: Vec<&str> = scopes.to_vec();
    s.sort_unstable();
    s.join(" ")
}

/// Stable, filename-safe tag for an email (FNV-1a, 64 bit).
// NOTE: not cryptographic; it only keeps emails out of file names. The plan
// asked for a SHA-256 prefix, but that needs a new direct dependency.
pub fn file_tag(email: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in email.trim().to_lowercase().bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

impl SecureStorage {
    fn in_dir(dir: PathBuf, use_keyring: bool, user: &str, file: &str) -> Self {
        Self { dir, use_keyring, user: user.into(), file: file.into() }
    }

    /// The legacy single-account entry; only used to migrate it.
    pub fn new() -> Self {
        Self::in_dir(data_dir(), true, LEGACY_USER, LEGACY_FILE)
    }

    /// Storage private to one account. The keyring user is the email.
    pub fn for_account(email: &str) -> Self {
        let file = format!("tokens-{}.enc", file_tag(email));
        Self::in_dir(data_dir(), true, &email.trim().to_lowercase(), &file)
    }

    /// Scratch namespace used while a sign-in is still anonymous.
    pub fn pending() -> Self {
        Self::in_dir(data_dir(), true, PENDING_USER, PENDING_FILE)
    }

    /// File-only storage in `dir`; `email: None` is the legacy namespace.
    #[cfg(test)]
    pub fn file_only(dir: PathBuf, email: Option<&str>) -> Self {
        match email {
            Some(e) => {
                let file = format!("tokens-{}.enc", file_tag(e));
                Self::in_dir(dir, false, e, &file)
            }
            None => Self::in_dir(dir, false, LEGACY_USER, LEGACY_FILE),
        }
    }

    fn entry(&self) -> Result<keyring::Entry, keyring::Error> {
        keyring::Entry::new(SERVICE, &self.user)
    }

    /// Loads the token map; an empty map means nothing is stored yet.
    pub(super) fn load(&self) -> Result<TokenMap, String> {
        if self.use_keyring {
            match self.entry().and_then(|e| e.get_password()) {
                Ok(json) => return serde_json::from_str(&json).map_err(|e| e.to_string()),
                Err(keyring::Error::NoEntry) => {}
                // No daemon / locked / headless: use the file instead.
                Err(keyring::Error::NoStorageAccess(_) | keyring::Error::PlatformFailure(_)) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        self.load_file()
    }

    fn load_file(&self) -> Result<TokenMap, String> {
        let blob = match std::fs::read(self.dir.join(&self.file)) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(TokenMap::new()),
            Err(e) => return Err(e.to_string()),
        };
        let key = crypto::load_or_create_key(&self.dir).map_err(|e| e.to_string())?;
        let plain = crypto::open(&key, &blob)?;
        serde_json::from_slice(&plain).map_err(|e| e.to_string())
    }

    pub(super) fn save(&self, map: &TokenMap) -> Result<(), String> {
        let json = serde_json::to_string(map).map_err(|e| e.to_string())?;

        if self.use_keyring {
            match self.entry().and_then(|e| e.set_password(&json)) {
                Ok(()) => return Ok(()),
                Err(keyring::Error::NoStorageAccess(_) | keyring::Error::PlatformFailure(_)) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        self.save_file(&json)
    }

    fn save_file(&self, json: &str) -> Result<(), String> {
        crypto::ensure_private_dir(&self.dir).map_err(|e| e.to_string())?;
        let key = crypto::load_or_create_key(&self.dir).map_err(|e| e.to_string())?;
        let blob = crypto::seal(&key, json.as_bytes())?;
        crypto::write_private(&self.dir.join(&self.file), &blob).map_err(|e| e.to_string())
    }

    /// Copies everything to `dest`, then wipes this namespace.
    pub fn move_to(&self, dest: &SecureStorage) -> Result<(), String> {
        let map = self.load()?;
        dest.save(&map)?;
        self.wipe();
        Ok(())
    }

    /// Removes this namespace's keyring entry and file.
    pub fn wipe(&self) {
        if self.use_keyring
            && let Ok(e) = self.entry()
        {
            let _ = e.delete_credential();
        }
        let _ = std::fs::remove_file(self.dir.join(&self.file));

        // WARN: `key.bin` is shared by every namespace, so it may only go
        // once the last token file is gone.
        let is_token_file = |n: String| n.starts_with("tokens") && n.ends_with(".enc");
        let others = std::fs::read_dir(&self.dir)
            .map(|d| d.flatten().any(|f| is_token_file(f.file_name().to_string_lossy().into())))
            .unwrap_or(false);
        if !others {
            let _ = std::fs::remove_file(self.dir.join("key.bin"));
        }
    }
}

#[async_trait::async_trait]
impl TokenStorage for SecureStorage {
    async fn set(&self, scopes: &[&str], token: TokenInfo) -> anyhow::Result<()> {
        let this = self.clone();
        let key = scope_key(scopes);

        // NOTE: keyring calls block (D-Bus round trips), so keep them off the
        // async worker threads.
        tokio::task::spawn_blocking(move || {
            let mut map = this.load().unwrap_or_default();
            map.insert(key, token);
            this.save(&map)
        })
        .await?
        .map_err(anyhow::Error::msg)
    }

    async fn get(&self, scopes: &[&str]) -> Option<TokenInfo> {
        let this = self.clone();
        let key = scope_key(scopes);
        tokio::task::spawn_blocking(move || this.load().ok()?.remove(&key)).await.ok()?
    }
}

#[cfg(test)]
mod tests;
