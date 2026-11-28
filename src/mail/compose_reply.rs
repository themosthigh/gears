//! Who a reply goes to, and the headers that thread it. Pure.

use super::compose::{Outgoing, reply_subject};
use super::ThreadMessage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyKind {
    Reply,
    ReplyAll,
}

/// Splits a comma separated address list (see `ThreadMessage::to`).
fn split(list: &str) -> Vec<String> {
    list.split(',').map(str::trim).filter(|a| !a.is_empty()).map(str::to_string).collect()
}

/// Adds `addr` unless it is empty, mine, or already there (case-insensitively).
fn push(into: &mut Vec<String>, addr: &str, me: &str, also_not_in: &[String]) {
    let known = |a: &String| a.eq_ignore_ascii_case(addr);
    if !addr.is_empty() && !addr.eq_ignore_ascii_case(me) && !into.iter().any(known) && !also_not_in.iter().any(known) {
        into.push(addr.to_string());
    }
}

/// To and Cc of an answer to `target`, written by `me`.
///
/// Reply goes to the Reply-To (else the sender); to the recipients again
/// when `target` is my own message. Reply all adds the other To and Cc
/// addresses. Mine is dropped and nothing appears twice, To winning over Cc.
pub fn recipients(kind: ReplyKind, me: &str, target: &ThreadMessage) -> (Vec<String>, Vec<String>) {
    let (mut to, mut cc) = (Vec::new(), Vec::new());

    if target.is_me {
        split(&target.to).iter().for_each(|a| push(&mut to, a, me, &[]));
    } else if target.reply_to.is_empty() {
        push(&mut to, &target.from_addr, me, &[]);
    } else {
        push(&mut to, &target.reply_to, me, &[]);
    }

    if kind == ReplyKind::ReplyAll {
        // The sender stays a recipient even when Reply-To took the first slot.
        if !target.is_me {
            push(&mut to, &target.from_addr, me, &[]);
            split(&target.to).iter().for_each(|a| push(&mut to, a, me, &[]));
        }
        let to_now = to.clone();
        split(&target.cc).iter().for_each(|a| push(&mut cc, a, me, &to_now));
    }
    (to, cc)
}

/// The message answering `target`, the newest of a conversation titled `subject`.
pub fn reply(kind: ReplyKind, me: &str, target: &ThreadMessage, subject: &str, body: &str, message_id: String) -> Outgoing {
    let (to, cc) = recipients(kind, me, target);

    // Replies cite the whole chain so far, then the message they answer.
    let mut references = target.references.clone();
    if let Some(id) = &target.rfc_id
        && !references.contains(id)
    {
        references.push(id.clone());
    }

    Outgoing {
        from: me.to_string(),
        to,
        cc,
        subject: reply_subject(subject),
        body: body.trim_end().to_string(),
        in_reply_to: target.rfc_id.clone(),
        references,
        message_id,
        thread_of: Some(target.id.clone()),
        ..Default::default()
    }
}

#[cfg(test)]
#[path = "compose_reply_tests.rs"]
mod tests;
