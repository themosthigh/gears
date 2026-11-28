//! The UIDVALIDITY guard: no write happens in a mailbox the cache no longer
//! agrees with.

use super::wire::Wire;
use crate::mail::{MailError, Validity};

/// SELECTs `mailbox` and refuses when its UIDVALIDITY differs from the one
/// the caller listed it under.
///
/// WARN: this must run before any STORE, MOVE or EXPUNGE of the mailbox; after
/// a renumbering the same UID names a different message.
// NOTE: a mailbox without a cached value (never synced) cannot be compared,
// so it passes; a cached value the server does not report is a mismatch.
pub async fn open(wire: &mut impl Wire, mailbox: &str, known: &Validity) -> Result<(), MailError> {
    let opened = wire.select(mailbox).await?;
    match (known.get(mailbox), opened.uid_validity) {
        (Some(cached), Some(server)) if cached == &server => Ok(()),
        (Some(_), _) => Err(MailError::MailboxChanged),
        (None, _) => Ok(()),
    }
}
