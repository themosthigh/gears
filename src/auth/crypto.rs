//! Encryption helpers for the token file fallback.
//!
//! WARN: without an OS keyring there is nowhere safe to keep the key, so it
//! sits in `key.bin` beside the ciphertext. This only protects against casual
//! leaks (backups, `cat`, committing the data dir by accident). Another
//! process running as the same user can read both files.
//! TODO: offer an argon2-derived passphrase key as a stronger fallback.

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};

/// First byte of every blob; lets a future format change be detected.
/// It is also bound into the AEAD as associated data so it cannot be edited.
const VERSION: u8 = 1;
const NONCE_LEN: usize = 24;

pub const KEY_LEN: usize = 32;
pub type KeyBytes = [u8; KEY_LEN];

/// Encrypts `plain` into `[version][nonce][ciphertext+tag]`.
/// A fresh random nonce per call is safe for XChaCha20's 192-bit nonce space.
pub fn seal(key: &KeyBytes, plain: &[u8]) -> Result<Vec<u8>, String> {
    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    let nonce = XChaCha20Poly1305::generate_nonce(&mut OsRng);
    let payload = Payload { msg: plain, aad: &[VERSION] };
    let ct = cipher.encrypt(&nonce, payload).map_err(|_| "encryption failed")?;

    let mut out = Vec::with_capacity(1 + NONCE_LEN + ct.len());
    out.push(VERSION);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// Reverses [`seal`]. Fails on a wrong key, tampering or truncation, without
/// telling the caller which one (the AEAD does not distinguish them).
pub fn open(key: &KeyBytes, blob: &[u8]) -> Result<Vec<u8>, String> {
    if blob.len() < 1 + NONCE_LEN || blob[0] != VERSION {
        return Err("unrecognised token file format".into());
    }

    let cipher = XChaCha20Poly1305::new(Key::from_slice(key));
    let nonce = XNonce::from_slice(&blob[1..1 + NONCE_LEN]);
    let payload = Payload { msg: &blob[1 + NONCE_LEN..], aad: &[VERSION] };
    cipher.decrypt(nonce, payload).map_err(|_| "token file could not be decrypted".into())
}

/// Creates `dir` (and parents) with mode 0700 when it does not exist yet.
pub fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)
}

/// Writes via a temp file in the same directory and renames it into place, so
/// a crash never leaves a half-written token file. Mode is 0600 from creation.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    fs::rename(tmp, path)
}

/// Loads `key.bin` from `dir`, generating it on first use.
pub fn load_or_create_key(dir: &Path) -> io::Result<KeyBytes> {
    let path = dir.join("key.bin");

    match fs::read(&path) {
        Ok(bytes) => bytes
            .try_into()
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "key.bin has wrong length")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            ensure_private_dir(dir)?;
            let key: KeyBytes = XChaCha20Poly1305::generate_key(&mut OsRng).into();
            write_private(&path, &key)?;
            Ok(key)
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(b: u8) -> KeyBytes {
        [b; KEY_LEN]
    }

    #[test]
    fn round_trip() {
        let blob = seal(&key(1), b"hello").unwrap();
        assert_eq!(open(&key(1), &blob).unwrap(), b"hello");
    }

    #[test]
    fn tampered_ciphertext_is_rejected() {
        let mut blob = seal(&key(1), b"hello").unwrap();
        let last = blob.len() - 1;
        blob[last] ^= 1;
        assert!(open(&key(1), &blob).is_err());
    }

    #[test]
    fn tampered_version_is_rejected() {
        let mut blob = seal(&key(1), b"hello").unwrap();
        blob[0] = 2;
        assert!(open(&key(1), &blob).is_err());
    }

    #[test]
    fn wrong_key_is_rejected() {
        let blob = seal(&key(1), b"hello").unwrap();
        assert!(open(&key(2), &blob).is_err());
    }

    #[test]
    fn truncated_blob_is_rejected() {
        assert!(open(&key(1), &[VERSION, 0, 0]).is_err());
    }
}
