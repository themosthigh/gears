//! Command templates for moving mail, and the move itself.
//!
//! WARN: the only text that varies is the UID set (plain numbers), a mailbox
//! name (quoted, line breaks refused) and a Gmail message id (a number).
//! NOTE: a bare `EXPUNGE` is never sent, it would also remove messages other
//! clients flagged `\Deleted`; only `UID EXPUNGE` of our own UIDs is.

use super::wire::{Server, Wire};
use crate::mail::MailError;

fn set(uids: &[u32]) -> String {
    uids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}

/// A mailbox name as an IMAP quoted string.
pub fn quote(mailbox: &str) -> Result<String, MailError> {
    if mailbox.contains(['\r', '\n', '\0']) {
        return Err(MailError::Protocol("invalid mailbox".into()));
    }
    Ok(format!("\"{}\"", mailbox.replace('\\', "\\\\").replace('"', "\\\"")))
}

pub fn move_command(uids: &[u32], to: &str) -> Result<String, MailError> {
    Ok(format!("UID MOVE {} {}", set(uids), quote(to)?))
}

pub fn copy_command(uids: &[u32], to: &str) -> Result<String, MailError> {
    Ok(format!("UID COPY {} {}", set(uids), quote(to)?))
}

pub fn deleted_command(uids: &[u32]) -> String {
    format!("UID STORE {} +FLAGS.SILENT (\\Deleted)", set(uids))
}

pub fn expunge_command(uids: &[u32]) -> String {
    format!("UID EXPUNGE {}", set(uids))
}

/// Gmail: takes the message out of INBOX while it stays in All Mail.
pub fn drop_inbox_command(uids: &[u32]) -> String {
    format!("UID STORE {} -X-GM-LABELS (\\Inbox)", set(uids))
}

pub fn search_msgid_command(msgid: u64) -> String {
    format!("UID SEARCH X-GM-MSGID {msgid}")
}

pub fn fetch_msgids_command(uids: &[u32]) -> String {
    format!("UID FETCH {} (UID X-GM-MSGID)", set(uids))
}

/// Whether `cmd` is one of the templates above; the real wire refuses the rest.
// WARN: "EXPUNGE" alone is not a template, and a line break ends a command.
pub fn is_move_command(cmd: &str) -> bool {
    const ALLOWED: [&str; 7] =
        ["UID MOVE ", "UID COPY ", "UID STORE ", "UID EXPUNGE ", "UID SEARCH X-GM-MSGID ", "UID FETCH ", "UID SEARCH "];
    ALLOWED.iter().any(|p| cmd.starts_with(p)) && !cmd.contains(['\r', '\n'])
}

/// Moves `uids` of the selected mailbox into `to`; returns the (old, new)
/// UIDs when the server says (COPYUID), else an empty list.
///
/// With MOVE it is one atomic command. Without it, COPY, then flag the
/// originals `\Deleted`, then `UID EXPUNGE` them (needs UIDPLUS, else
/// `Unsupported`): each step runs only after the previous one answered OK,
/// so a failed COPY never deletes anything.
pub async fn move_to(wire: &mut impl Wire, server: Server, uids: &[u32], to: &str) -> Result<Vec<(u32, u32)>, MailError> {
    if server.move_ {
        return Ok(wire.exec(&move_command(uids, to)?).await?.copyuid);
    }
    if !server.uidplus {
        return Err(MailError::Unsupported);
    }

    let copied = wire.exec(&copy_command(uids, to)?).await?;
    wire.exec(&deleted_command(uids)).await?;
    wire.exec(&expunge_command(uids)).await?;
    Ok(copied.copyuid)
}

/// Removes `uids` of the selected mailbox for good (STORE `\Deleted`, then `UID EXPUNGE`).
pub async fn delete(wire: &mut impl Wire, server: Server, uids: &[u32]) -> Result<(), MailError> {
    if !server.uidplus {
        return Err(MailError::Unsupported);
    }
    wire.exec(&deleted_command(uids)).await?;
    wire.exec(&expunge_command(uids)).await?;
    Ok(())
}
