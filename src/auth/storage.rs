//! `TokenStorage` backed by the OS keyring, falling back to an encrypted file.
//!
//! All tokens live in one JSON map keyed by the (sorted) scope set, so the same
//! storage serves every scope combination yup-oauth2 asks about.
//! NOTE: tokens are never written in plaintext outside the keyring, and are
//! never logged.

use std::collections::BTreeMap;
use std::path::PathBuf;

use yup_oauth2::storage::{TokenInfo, TokenStorage};

use super::crypto;

const SERVICE: &str = "gears";
const KEYRING_USER: &str = "google-oauth";
const TOKEN_FILE: &str = "tokens.enc";

type TokenMap = BTreeMap<String, TokenInfo>;

#[derive(Clone)]
pub struct SecureStorage {
    /// Where `tokens.enc` and `key.bin` live when the keyring is unusable.
    dir: PathBuf,
    /// Tests turn this off so they never touch the developer's real keyring.
    use_keyring: bool,
}

/// `$XDG_DATA_HOME/gears` (or the platform equivalent).
pub fn data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("gears")
}

/// Order-independent key for a scope set.
fn scope_key(scopes: &[&str]) -> String {
    let mut s: Vec<&str> = scopes.to_vec();
    s.sort_unstable();
    s.join(" ")
}

impl SecureStorage {
    pub fn new() -> Self {
        Self { dir: data_dir(), use_keyring: true }
    }

    #[cfg(test)]
    pub fn file_only(dir: PathBuf) -> Self {
        Self { dir, use_keyring: false }
    }

    fn entry(&self) -> Result<keyring::Entry, keyring::Error> {
        keyring::Entry::new(SERVICE, KEYRING_USER)
    }

    /// Loads the token map; an empty map means nothing is stored yet.
    fn load(&self) -> Result<TokenMap, String> {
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
        let blob = match std::fs::read(self.dir.join(TOKEN_FILE)) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(TokenMap::new()),
            Err(e) => return Err(e.to_string()),
        };
        let key = crypto::load_or_create_key(&self.dir).map_err(|e| e.to_string())?;
        let plain = crypto::open(&key, &blob)?;
        serde_json::from_slice(&plain).map_err(|e| e.to_string())
    }

    fn save(&self, map: &TokenMap) -> Result<(), String> {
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
        crypto::write_private(&self.dir.join(TOKEN_FILE), &blob).map_err(|e| e.to_string())
    }

    /// Removes every stored copy (keyring entry and fallback files).
    pub fn wipe(&self) {
        if self.use_keyring
            && let Ok(e) = self.entry()
        {
            let _ = e.delete_credential();
        }
        let _ = std::fs::remove_file(self.dir.join(TOKEN_FILE));
        let _ = std::fs::remove_file(self.dir.join("key.bin"));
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
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn token(s: &str) -> TokenInfo {
        TokenInfo {
            access_token: Some(s.into()),
            refresh_token: Some("r".into()),
            expires_at: None,
            id_token: None,
        }
    }

    #[tokio::test]
    async fn file_fallback_is_private_and_not_plaintext() {
        let dir = tempfile::tempdir().unwrap();
        let st = SecureStorage::file_only(dir.path().join("gears"));
        st.set(&["a"], token("SECRET-TOKEN")).await.unwrap();

        for f in ["tokens.enc", "key.bin"] {
            let mode = std::fs::metadata(st.dir.join(f)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{f}");
        }
        let dir_mode = std::fs::metadata(&st.dir).unwrap().permissions().mode();
        assert_eq!(dir_mode & 0o777, 0o700);

        let raw = std::fs::read(st.dir.join("tokens.enc")).unwrap();
        assert!(!String::from_utf8_lossy(&raw).contains("SECRET-TOKEN"));
        assert_eq!(st.get(&["a"]).await.unwrap().access_token.as_deref(), Some("SECRET-TOKEN"));
    }

    #[tokio::test]
    async fn keyed_by_scope_set_ignoring_order() {
        let dir = tempfile::tempdir().unwrap();
        let st = SecureStorage::file_only(dir.path().to_path_buf());
        st.set(&["a", "b"], token("ab")).await.unwrap();
        st.set(&["c"], token("c")).await.unwrap();

        assert_eq!(st.get(&["b", "a"]).await.unwrap().access_token.as_deref(), Some("ab"));
        assert_eq!(st.get(&["c"]).await.unwrap().access_token.as_deref(), Some("c"));
        assert!(st.get(&["a"]).await.is_none());
    }
}
