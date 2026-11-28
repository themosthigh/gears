//! Files queued on a draft, with Gmail's 25 MB message limit enforced on the
//! size they will have once base64-encoded into the message.

use std::path::{Path, PathBuf};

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

    pub fn remove(&mut self, index: usize) -> Option<Attached> {
        (index < self.items.len()).then(|| self.items.remove(index))
    }
}

/// File name safe to put in a `filename=` parameter: no separators, quotes
/// or control characters.
// WARN: the raw name comes from the file system and may hold CR/LF or quotes.
fn safe_name(path: &Path) -> String {
    let raw = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name: String = raw.chars().filter(|c| !c.is_control() && !matches!(c, '"' | '/' | '\\')).collect();
    let name = name.trim().to_string();
    if name.is_empty() { "attachment".into() } else { name }
}

fn guess_mime(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "txt" | "log" => "text/plain",
        "html" | "htm" => "text/html",
        "csv" => "text/csv",
        "pdf" => "application/pdf",
        "zip" => "application/zip",
        "json" => "application/json",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "mp4" => "video/mp4",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "odt" => "application/vnd.oasis.opendocument.text",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
#[path = "attachments_tests.rs"]
mod tests;
