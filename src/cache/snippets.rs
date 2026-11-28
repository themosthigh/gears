// DUMMY
//! Fills in the snippets the backfill left out. The head of a mailbox is
//! fetched with its snippet; older rows come without one (reading the start
//! of every body is the dearest part of a summary) and get it here, newest first.

use std::time::Instant;

use crate::auth::Account;
use crate::mail::MailboxSync;

use super::pacing::{BACKFILL_MAX, BACKFILL_MIN, next_chunk};
use super::store::Store;
use super::ms;

/// Rows asked for per command to start with.
const START: usize = 200;

/// Fetches the missing snippets of the window, newest first. Each row is
/// asked for once per run (a message without any text stays empty). Returns
/// how many snippets were saved.
pub async fn run(store: &Store, remote: &dyn MailboxSync, acct: &Account, mailbox: &str) -> anyhow::Result<usize> {
    let began = Instant::now();
    let Some(st) = store.state(mailbox).await? else { return Ok(0) };
    let mut pending = store.lacking_snippets(mailbox, st.floor_uid).await?.into_iter();
    let (mut saved, mut size) = (0, START);

    loop {
        let batch: Vec<u32> = pending.by_ref().take(size).collect();
        if batch.is_empty() || store.cancel.is_cancelled() {
            break;
        }
        store.gate.yield_to_foreground().await;

        let lap = Instant::now();
        let got = remote.fetch_snippets(acct, mailbox, &batch).await?;
        let found: Vec<(u32, String)> = got.into_iter().filter(|(_, s)| !s.is_empty()).collect();
        store.set_snippets(mailbox, &found).await?;
        saved += found.len();

        tracing::debug!(target: "gears::cache", rows = batch.len(), ms = ms(lap), ms_per_row = ms(lap) / batch.len() as u64, "snippet chunk");
        size = next_chunk(size, lap.elapsed(), batch.len()).clamp(BACKFILL_MIN, BACKFILL_MAX);
    }
    tracing::debug!(target: "gears::cache", saved, ms = ms(began), "snippets finished");
    Ok(saved)
}
