// DUMMY
//! The individual steps of a mailbox sync (see `sync.rs` for the order).

use crate::auth::Account;
use crate::mail::{MailError, MailboxSync, RemoteRow};

use super::convert::row_from_remote;
use super::models::{MailboxState, MessageRow};
use super::plan;
use super::store::Store;

/// Rows of one chunk, ready to commit.
pub struct Chunk {
    pub rows: Vec<MessageRow>,
}

/// Fetches the summaries of `uids`. Without `snippets` the rows come without
/// one (a lazy pass fills them in, see `snippets.rs`). Thread data is NOT
/// fetched: it is worked out from the cache afterwards (`commit_chunk`).
pub async fn fetch_chunk(remote: &dyn MailboxSync, acct: &Account, mailbox: &str, uids: &[u32], snippets: bool) -> Result<Chunk, MailError> {
    let fetched: Vec<RemoteRow> = remote.fetch_rows(acct, mailbox, uids, snippets).await?;
    let rows = fetched.iter().filter(|r| r.uid != 0).map(|r| row_from_remote(mailbox, r)).collect();
    Ok(Chunk { rows })
}

/// Commits a chunk with the state it justifies, then derives the thread rows
/// of its conversations from the cache. A failure of the second step only
/// leaves the old (approximate) thread rows, so it never fails the sync.
pub async fn commit_chunk(store: &Store, rows: &[MessageRow], st: &MailboxState, trim: Option<u32>, me: &str) -> anyhow::Result<()> {
    store.commit_window(rows, &[], st, trim).await?;

    let mut thrids: Vec<i64> = rows.iter().filter_map(|r| r.thrid).collect();
    thrids.sort_unstable();
    thrids.dedup();
    if let Err(e) = store.refresh_threads(&thrids, me).await {
        tracing::warn!(target: "gears::cache", error = %e, "thread rows not refreshed");
    }
    Ok(())
}

/// Asks the server for the mailbox's unread count (a cheap STATUS) and keeps it.
pub async fn refresh_unseen(store: &Store, remote: &dyn MailboxSync, acct: &Account, mailbox: &str) -> anyhow::Result<()> {
    if let Ok(n) = remote.unseen(acct, mailbox).await {
        store.set_unseen(mailbox, n).await?;
        store.set_folder_unread(mailbox, n).await?;
    }
    Ok(())
}

/// Brings the `\Seen` and `\Flagged` flags of the window in line with the server.
pub async fn sync_flags(store: &Store, remote: &dyn MailboxSync, acct: &Account, mailbox: &str, floor: u32) -> anyhow::Result<()> {
    use super::repo_rows::Flag;

    let server = remote.flag_sets(acct, mailbox, floor).await?;
    let cached = store.flags_from(mailbox, floor).await?;
    let diff = plan::flag_diff(&cached, &server, floor);
    if diff.is_empty() {
        return Ok(());
    }

    for (uids, flag, value) in [
        (&diff.unread_on, Flag::Unread, true),
        (&diff.unread_off, Flag::Unread, false),
        (&diff.starred_on, Flag::Starred, true),
        (&diff.starred_off, Flag::Starred, false),
    ] {
        if !uids.is_empty() {
            store.set_flags(mailbox, uids, flag, value).await?;
        }
    }
    Ok(())
}

/// Compares the window with the server's UIDs: drops expunged (or moved
/// away) rows and fetches any the cache lacks. Returns the rows it healed.
pub async fn reconcile(
    store: &Store,
    remote: &dyn MailboxSync,
    acct: &Account,
    st: &MailboxState,
) -> anyhow::Result<Option<Chunk>> {
    let server = remote.uids_since(acct, &st.mailbox, st.floor_uid).await?;
    let cached = store.uids_from(&st.mailbox, st.floor_uid).await?;

    let gone = plan::expunged(&cached, &server);
    if !gone.is_empty() {
        store.remove_uids(&st.mailbox, &gone).await?;
    }
    let lacking = plan::missing(&cached, &server, st.floor_uid);
    if lacking.is_empty() {
        return Ok(None);
    }
    Ok(Some(fetch_chunk(remote, acct, &st.mailbox, &lacking, true).await?))
}
