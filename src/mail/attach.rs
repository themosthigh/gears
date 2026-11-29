//! Files on their way out. The UI only names them (path, display name, type);
//! the bytes are read here, at send time, off the UI thread, so a file that
//! changed or vanished after it was attached is caught at the last moment.

use std::io::Read;
use std::path::PathBuf;

use super::{MailError, Outgoing};
use crate::compose::attachments::{Attached, LIMIT_BYTES, encoded_size};
use crate::compose::mime::clean_filename;

/// One attachment of an [`Outgoing`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutFile {
    /// Where the bytes come from; read by [`load`].
    pub path: PathBuf,
    /// As shown to the receiver; cleaned again by the builder.
    pub name: String,
    pub mime: String,
    /// Empty until loaded; the builder refuses an empty file.
    pub bytes: Vec<u8>,
}

/// The files the composer lists, as unread attachments.
pub fn out_files(items: &[Attached]) -> Vec<OutFile> {
    items.iter().map(|a| OutFile { path: a.path.clone(), name: a.name.clone(), mime: a.mime.clone(), bytes: Vec::new() }).collect()
}

/// Most raw bytes one file may have before its encoded form alone is too big.
const RAW_CAP: u64 = LIMIT_BYTES / 4 * 3;

/// Reads every file that is not loaded yet. Pure file I/O, no async.
// NOTE: sizes are checked as they are read (not from metadata alone), so a
// file that grew since it was attached cannot push the message over the cap.
pub fn read_all(files: &mut [OutFile]) -> Result<(), MailError> {
    let mut total: u64 = files.iter().filter(|f| !f.bytes.is_empty()).map(|f| encoded_size(f.bytes.len() as u64)).sum();

    for f in files.iter_mut().filter(|f| f.bytes.is_empty()) {
        let file = std::fs::File::open(&f.path).map_err(|_| MailError::Invalid("an attachment could not be read"))?;
        let is_file = file.metadata().map(|m| m.is_file()).unwrap_or(false);

        let mut bytes = Vec::new();
        file.take(RAW_CAP + 1).read_to_end(&mut bytes).map_err(|_| MailError::Invalid("an attachment could not be read"))?;
        if !is_file || bytes.is_empty() {
            return Err(MailError::Invalid("an attachment is empty or no longer a file"));
        }

        total += encoded_size(bytes.len() as u64);
        if bytes.len() as u64 > RAW_CAP || total > LIMIT_BYTES {
            return Err(MailError::Invalid("the attachments are too large"));
        }
        f.name = clean_filename(&f.name);
        f.bytes = bytes;
    }
    Ok(())
}

/// A copy of `out` with its attachments read, on a blocking thread.
pub async fn load(out: &Outgoing) -> Result<Outgoing, MailError> {
    let mut copy = out.clone();
    tokio::task::spawn_blocking(move || read_all(&mut copy.attachments).map(|()| copy))
        .await
        .map_err(|_| MailError::Invalid("an attachment could not be read"))?
}

#[cfg(test)]
#[path = "attach_tests.rs"]
mod tests;
