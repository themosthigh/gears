// DUMMY
//! Starting points of a sync: a mailbox never seen, and a first look at its newest UIDs.

use crate::auth::Account;
use crate::mail::{MailError, MailboxSync, RemoteBox};

use super::models::MailboxState;
use super::plan;

/// The state of a mailbox that has nothing cached yet.
pub fn blank(mailbox: &str, r: &RemoteBox, at: i64) -> MailboxState {
    MailboxState {
        mailbox: mailbox.to_string(),
        uid_validity: r.uid_validity,
        uid_next: 1,
        highest_modseq: r.highest_modseq.map(|m| m as i64),
        exists_count: 0,
        floor_uid: r.uid_next,
        complete: false,
        unseen: None,
        synced_at: 0,
        reconciled_at: 0,
        touched_at: at,
    }
}

/// First sync: only the newest UIDs, widening the search while the mailbox
/// is sparse. Returns them with the UID the search started at, and how many
/// searches it took.
pub async fn initial_uids(remote: &dyn MailboxSync, acct: &Account, mailbox: &str, rbox: &RemoteBox) -> Result<(Vec<u32>, u32, usize), MailError> {
    let mut attempt = 0;
    loop {
        let from = plan::initial_from(rbox.uid_next, attempt);
        let found = remote.uids_since(acct, mailbox, from).await?;
        attempt += 1;
        if found.iter().filter(|u| **u >= from).count() >= plan::HEAD_CHUNK || from == 1 {
            return Ok((found, from, attempt as usize));
        }
    }
}
