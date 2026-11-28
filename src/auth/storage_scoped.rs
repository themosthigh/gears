//! Per-scope-set operations on a token namespace.

use super::storage::{SecureStorage, scope_key};

impl SecureStorage {
    /// Deletes the token saved for exactly this scope set and leaves every
    /// other entry (the Gmail grant!) alone.
    pub fn forget(&self, scopes: &[&str]) -> Result<(), String> {
        let mut map = self.load()?;

        if map.remove(&scope_key(scopes)).is_some() {
            self.save(&map)?;
        }

        Ok(())
    }
}
