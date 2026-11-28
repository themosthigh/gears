// DUMMY
//! Renders flag steps as fixed command templates and sends them.
//!
//! WARN: the only text that varies is the UID set (plain numbers) and the
//! flag atom (one of two constants); nothing a user typed reaches a command.

use async_trait::async_trait;

use super::plan::{Flag, Step};
use crate::mail::MailError;

/// UIDs per command, to keep command lines short for huge selections.
const CHUNK: usize = 500;

/// The two things a flag change needs from a connection. The real one is
/// `session.rs`; tests use a recording fake.
#[async_trait]
pub trait Wire: Send {
    /// Opens `mailbox` read-write (STORE needs it).
    async fn select(&mut self, mailbox: &str) -> Result<(), MailError>;

    /// Sends the commands in one pipelined round trip; every one must be OK.
    async fn uid_store(&mut self, commands: &[String]) -> Result<(), MailError>;
}

/// `UID STORE 1,2,3 +FLAGS.SILENT (\Seen)`.
// NOTE: .SILENT stops the server echoing the new flags back; the cache is
// patched locally after the answer, so the echo would only cost bytes.
pub fn store_command(uids: &[u32], flag: Flag, add: bool) -> String {
    let set: Vec<String> = uids.iter().map(u32::to_string).collect();
    let sign = if add { '+' } else { '-' };
    format!("UID STORE {} {sign}FLAGS.SILENT ({})", set.join(","), flag.atom())
}

/// Whether `cmd` is one of the templates above (the real wire checks this).
pub fn is_store_command(cmd: &str) -> bool {
    cmd.starts_with("UID STORE ") && !cmd.contains(['\r', '\n'])
}

/// The commands of one step, in chunks.
pub fn commands(step: &Step) -> Vec<String> {
    step.uids.chunks(CHUNK).map(|c| store_command(c, step.flag, step.add)).collect()
}

/// Runs the steps in order: SELECT the mailbox, then its commands.
/// Stops at the first failure; STOREs are idempotent, so a retry is safe.
pub async fn run_flags(wire: &mut impl Wire, steps: &[Step]) -> Result<(), MailError> {
    for step in steps.iter().filter(|s| !s.uids.is_empty()) {
        wire.select(&step.mailbox).await?;
        wire.uid_store(&commands(step)).await?;
    }
    Ok(())
}
