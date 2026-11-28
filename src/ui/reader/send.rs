//! Sending the reply box: builds the outgoing message from the open
//! conversation and hands it to the source.

use std::hash::{DefaultHasher, Hash, Hasher};

use relm4::prelude::*;

use super::state::{Cmd, MessageView, Out};
use crate::mail::{self, ReplyKind, new_message_id};

/// What a message is made of, so an unchanged retry can reuse its Message-ID.
pub(super) fn fingerprint(account: &str, target: &str, kind: ReplyKind, text: &str) -> u64 {
    let mut h = DefaultHasher::new();
    (account, target, kind == ReplyKind::ReplyAll, text).hash(&mut h);
    h.finish()
}

/// The Message-ID kept in `slot` when it was made for `print`, else a new one
/// (which replaces it).
// NOTE: a send that failed after the server took the message (a timeout
// before the answer) is sent again with the same id, so the server sees one
// message. Changed text or recipients are a different message and get a new id.
pub(super) fn stable_id(slot: &mut Option<(u64, String)>, print: u64, make: impl FnOnce() -> String) -> String {
    match slot {
        Some((p, id)) if *p == print => id.clone(),
        _ => {
            let id = make();
            *slot = Some((print, id.clone()));
            id
        }
    }
}

impl MessageView {
    /// Answers the newest message of the open thread; the result arrives as
    /// `Cmd::Sent`. The box stays locked until then and keeps its text if it fails.
    pub(super) fn send(&mut self, text: String, kind: ReplyKind, sender: &ComponentSender<Self>) {
        let (Some(acct), Some(cur)) = (self.account.clone(), self.current.clone()) else { return };
        let Some(target) = self.thread.last().cloned() else {
            let _ = sender.output(Out::Toast("Wait for the message to finish loading".into()));
            return;
        };
        self.reply.set_busy(true);

        let print = fingerprint(&acct.email, &target.id, kind, &text);
        let id = stable_id(&mut self.draft, print, || new_message_id(&acct.email));
        let out = mail::reply(kind, &acct.email, &target, &cur.subject, &text, id);

        let source = self.source.clone();
        sender.oneshot_command(async move { Cmd::Sent(cur.id.clone(), source.send_message(&acct, out).await) });
    }
}

#[cfg(test)]
#[path = "send_tests.rs"]
mod tests;
