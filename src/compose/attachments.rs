//! Files queued on a draft, with Gmail's 25 MB message limit enforced on the
//! size they will have once base64-encoded into the message.

use std::path::{Path, PathBuf};

use super::mime::{clean_filename, guess_mime};

/// Gmail's cap on a whole message.
pub const LIMIT_BYTES: u64 = 25 * 1024 * 1024;

/// Allowance per attachment for MIME headers and boundaries.
const PART_OVERHEAD: u64 = 256;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attached {
    pub path: PathBuf,
    pub name: String,
    pub mime: String,
    /// Raw size on disk.
    pub size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Adding it would push the message over [`LIMIT_BYTES`].
    TooLarge,
    Empty,
    NotAFile,
    /// The same path is already attached. Still added; the UI may warn.
    Duplicate,
}

/// What a successful add reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Added {
    pub index: usize,
    /// `Some(Reason::Duplicate)` when the path was attached already.
    pub flag: Option<Reason>,
}

#[derive(Debug, Clone, Default)]
pub struct AttachmentSet {
    pub items: Vec<Attached>,
}

/// Size of one attachment inside the message: base64 (4 bytes per 3, padded),
/// a CRLF per 76 columns and a fixed header allowance.
pub fn encoded_size(size: u64) -> u64 {
    let b64 = size.div_ceil(3) * 4;
    b64 + b64.div_ceil(76) * 2 + PART_OVERHEAD
}

impl AttachmentSet {
    pub fn encoded_total(&self) -> u64 {
        self.items.iter().map(|a| encoded_size(a.size)).sum()
    }

    /// Reads metadata from disk and adds the file, or says why not.
    pub fn try_add(&mut self, path: &Path) -> Result<Added, Reason> {
        let meta = std::fs::metadata(path).map_err(|_| Reason::NotAFile)?;
        if !meta.is_file() {
            return Err(Reason::NotAFile);
        }
        self.try_add_sized(path, meta.len())
    }

    /// Disk-free core of [`try_add`](Self::try_add).
    pub fn try_add_sized(&mut self, path: &Path, size: u64) -> Result<Added, Reason> {
        if size == 0 {
            return Err(Reason::Empty);
        }
        if self.encoded_total() + encoded_size(size) > LIMIT_BYTES {
            return Err(Reason::TooLarge);
        }

        let duplicate = self.items.iter().any(|a| a.path == path);
        let name = safe_name(path);
        let mime = guess_mime(&name).to_string();
        self.items.push(Attached { path: path.to_path_buf(), name, mime, size });

        Ok(Added { index: self.items.len() - 1, flag: duplicate.then_some(Reason::Duplicate) })
    }

    /// Adds every path it can; returns one sentence per file that was refused
    /// or only added with a warning (a duplicate), ready to show.
    pub fn add_paths(&mut self, paths: &[PathBuf]) -> Vec<String> {
        let mut problems = Vec::new();
        for p in paths {
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            match self.try_add(p) {
                Ok(added) => problems.extend(added.flag.map(|r| explain(&name, r))),
                Err(why) => problems.push(explain(&name, why)),
            }
        }
        problems
    }

    pub fn remove(&mut self, index: usize) -> Option<Attached> {
        (index < self.items.len()).then(|| self.items.remove(index))
    }
}

/// What to tell the person about a file that was not added.
pub fn explain(name: &str, why: Reason) -> String {
    match why {
        Reason::TooLarge => format!("{name} is too large: a message holds {} MB at most", LIMIT_BYTES / (1024 * 1024)),
        Reason::Empty => format!("{name} is empty"),
        Reason::NotAFile => format!("{name} is not a file"),
        Reason::Duplicate => format!("{name} is already attached"),
    }
}

/// File name of `path` as it will appear on the message.
fn safe_name(path: &Path) -> String {
    clean_filename(&path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

#[cfg(test)]
#[path = "attachments_tests.rs"]
mod tests;
