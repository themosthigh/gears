//! Runs a planned bulk action and reports what happened to each id.

use std::collections::HashMap;

use super::super::folders::FolderMap;
use super::flags::{CHUNK, run_flags};
use super::plan::plan;
use super::plan_moves::{MoveStep, Op, is_move, plan_moves};
use super::wire::{Server, Wire};
use super::{guard, moves};
use crate::mail::{ApplyReport, BulkAction, MailError, Moved, Validity, message_id};

/// Plans and runs `action` over `ids`. An error means nothing was planned or
/// the connection broke; per-id refusals come back inside the report so the
/// caller rolls back only those rows.
pub async fn run(wire: &mut impl Wire, ids: &[String], action: &BulkAction, map: &FolderMap, known: &Validity) -> Result<ApplyReport, MailError> {
    let mut report = ApplyReport::default();

    if !is_move(action) {
        // One step per mailbox, run apart so one bad mailbox fails only its ids.
        for step in plan(ids, action)? {
            let outcome = run_flags(wire, std::slice::from_ref(&step), known).await;
            note(&mut report, &step.mailbox, &step.uids, outcome, Kept::Flags);
        }
        return Ok(report);
    }

    let steps = plan_moves(ids, action, map)?;
    let server = if steps.is_empty() { Server::default() } else { wire.server().await? };
    for step in &steps {
        run_step(wire, step, server, known, &mut report).await;
    }

    // Ids the plan skipped are already where the action wants them.
    let touched: Vec<&str> = steps.iter().map(|s| s.from.as_str()).collect();
    for id in ids.iter().filter(|id| crate::mail::split_id(id).is_some_and(|(m, _)| !touched.contains(&m))) {
        report.done.push(Moved { from: id.clone(), to: Some(id.clone()), stays: true });
    }
    Ok(report)
}

/// How a successful batch leaves the messages in their mailbox.
#[derive(Clone, Copy)]
enum Kept {
    /// Flag change: still there, same id.
    Flags,
    /// Still there under the same id (Inbox label dropped in All Mail).
    SameId,
    /// Still there, and a copy exists elsewhere.
    Copied,
    /// Gone from the mailbox.
    Gone,
}

/// Records the outcome of one batch of `uids` of `mailbox` into `report`.
fn note(report: &mut ApplyReport, mailbox: &str, uids: &[u32], outcome: Result<(), MailError>, kept: Kept) {
    for uid in uids {
        let id = message_id(mailbox, *uid);
        match &outcome {
            Ok(()) => {
                let stays = !matches!(kept, Kept::Gone);
                let to = matches!(kept, Kept::SameId).then(|| id.clone());
                report.done.push(Moved { from: id, to, stays });
            }
            Err(e) => report.failed.push((id, e.clone())),
        }
    }
}

async fn run_step(wire: &mut impl Wire, step: &MoveStep, server: Server, known: &Validity, report: &mut ApplyReport) {
    // WARN: the guard comes first; on a mismatch nothing is written.
    if let Err(e) = guard::open(wire, &step.from, known).await {
        note(report, &step.from, &step.uids, Err(e), Kept::Gone);
        return;
    }

    let target = match &step.op {
        Op::Move { to } | Op::Copy { to } => Some(to.as_str()),
        _ => None,
    };
    let mut msgids: HashMap<u32, u64> = HashMap::new();
    let mut new_uids: HashMap<u32, u32> = HashMap::new();

    for chunk in step.uids.chunks(CHUNK) {
        // Remember the Gmail ids first: after a move the old UIDs mean nothing,
        // and the ids let us find the messages again when COPYUID is missing.
        if target.is_some()
            && let Ok(r) = wire.exec(&moves::fetch_msgids_command(chunk)).await
        {
            msgids.extend(r.msgids);
        }

        let outcome = chunk_op(wire, server, &step.op, chunk).await;
        if let Ok(pairs) = &outcome {
            new_uids.extend(pairs.iter().copied());
        }
        let kept = match step.op {
            Op::DropInbox => Kept::SameId,
            Op::Copy { .. } => Kept::Copied,
            _ => Kept::Gone,
        };
        note(report, &step.from, chunk, outcome.map(|_| ()), kept);
    }

    let Some(to) = target else { return };
    let missing: Vec<u32> = step.uids.iter().copied().filter(|u| !new_uids.contains_key(u)).collect();
    if !missing.is_empty() {
        new_uids.extend(locate(wire, to, &missing, &msgids).await);
    }
    for m in report.done.iter_mut().filter(|m| m.to.is_none()) {
        if let Some((_, uid)) = crate::mail::split_id(&m.from).filter(|(mb, _)| *mb == step.from)
            && let Some(new) = new_uids.get(&uid)
        {
            m.to = Some(message_id(to, *new));
        }
    }
}

async fn chunk_op(wire: &mut impl Wire, server: Server, op: &Op, uids: &[u32]) -> Result<Vec<(u32, u32)>, MailError> {
    match op {
        Op::Move { to } => moves::move_to(wire, server, uids, to).await,
        Op::Copy { to } => Ok(wire.exec(&moves::copy_command(uids, to)?).await?.copyuid),
        Op::DropInbox => wire.exec(&moves::drop_inbox_command(uids)).await.map(|_| vec![]),
        Op::Delete => moves::delete(wire, server, uids).await.map(|_| vec![]),
    }
}

/// Fallback when the server gave no COPYUID: find the messages in `to` by
/// their Gmail message id. A message found more than once is left unmapped.
async fn locate(wire: &mut impl Wire, to: &str, missing: &[u32], msgids: &HashMap<u32, u64>) -> HashMap<u32, u32> {
    let mut found = HashMap::new();
    if wire.select(to).await.is_err() {
        return found;
    }
    for uid in missing {
        let Some(msgid) = msgids.get(uid) else { continue };
        if let Ok(r) = wire.exec(&moves::search_msgid_command(*msgid)).await
            && let [new] = r.found[..]
        {
            found.insert(*uid, new);
        }
    }
    found
}

