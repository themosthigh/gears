//! Sending the reply box: builds the outgoing message from the open
//! conversation and hands it to the source.

use std::hash::{DefaultHasher, Hash, Hasher};

use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::state::{Cmd, MessageView, Out};
use crate::compose::html_out::sanitize_outgoing;
use crate::compose::plain::to_plain;
use crate::compose::quote::{self, Quoted};
use super::composer_layout::ReplyCtx;
use crate::compose::line;
use crate::mail::{self, ReplyKind, ThreadMessage, new_message_id};
use crate::ui::compose::{self, Prefill};

/// Most of the original that is quoted back; a long thread stays readable.
const QUOTE_LIMIT: usize = 20_000;
/// Largest original whose own HTML is quoted.
const QUOTE_HTML_LIMIT: usize = 200_000;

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

/// What the reply box starts from for `target`: the line to type in plus the
/// quoted original (its own HTML when it has some, else its text), and who
/// each mode would write to.
pub(super) fn reply_ctx(me: &str, target: &ThreadMessage, subject: &str) -> ReplyCtx {
    let q = Quoted {
        from_name: target.from.clone(),
        from_email: target.from_addr.clone(),
        date: target.date.clone(),
        subject: subject.to_string(),
        text: target.body.chars().take(QUOTE_LIMIT).collect(),
        ..Default::default()
    };
    // NOTE: a huge original is quoted as text; the editor would choke on its markup.
    let html = target.html.as_deref().filter(|h| h.len() <= QUOTE_HTML_LIMIT);

    ReplyCtx {
        me: me.to_string(),
        draft: quote::reply_draft(&q, html),
        reply: mail::recipients(ReplyKind::Reply, me, target),
        reply_all: mail::recipients(ReplyKind::ReplyAll, me, target),
    }
}

/// The message as it leaves: the editor's HTML (which holds the quoted
/// original, folded or not), sanitized, and its plain-text twin.
// WARN: the editor's HTML is never trusted; `sanitize_outgoing` is the only
// way either part reaches the mail layer.
pub(super) fn final_body(editor_html: &str) -> (String, String) {
    let html = sanitize_outgoing(editor_html);
    let plain = to_plain(&html);
    (html, plain)
}

impl MessageView {
    /// Re-reads the open thread into the reply box (recipients and quote).
    pub(super) fn refresh_reply_context(&self) {
        let (Some(acct), Some(cur), Some(target)) = (&self.account, &self.current, self.thread.last()) else { return };
        self.reply.set_context(reply_ctx(&acct.email, target, &cur.subject));
    }

    /// Answers the newest message of the open thread; the result arrives as
    /// `Cmd::Sent`. The box stays locked until then and keeps its text if it fails.
    pub(super) fn send(&mut self, html: String, kind: ReplyKind, line: String, sender: &ComponentSender<Self>) {
        let (Some(acct), Some(cur)) = (self.account.clone(), self.current.clone()) else { return };
        let Some(target) = self.thread.last().cloned() else {
            let _ = sender.output(Out::Toast("Wait for the message to finish loading".into()));
            return;
        };

        // The recipient line is authoritative; it is checked again here, whatever the box did.
        let (_, base_cc) = mail::recipients(kind, &acct.email, &target);
        let Ok((to, cc)) = line::parse(&line, &base_cc) else {
            let _ = sender.output(Out::Toast("Check the recipient addresses".into()));
            return;
        };
        self.reply.set_busy(true);

        let print = fingerprint(&acct.email, &target.id, kind, &format!("{line}\u{0}{html}"));
        let id = stable_id(&mut self.draft, print, || new_message_id(&acct.email));
        let (html, plain) = final_body(&html);
        let mut out = mail::reply(kind, &acct.email, &target, &cur.subject, &plain, id);
        (out.to, out.cc, out.html) = (to, cc, Some(html));

        let source = self.source.clone();
        sender.oneshot_command(async move { Cmd::Sent(cur.id.clone(), source.send_message(&acct, out).await) });
    }

    /// Opens the draft in a composer window with the same recipients. The
    /// draft stays in the reply box too, since that window cannot send yet.
    // TODO(M4.6): move the draft out of the reply box once the window sends.
    pub(super) fn pop_out(&self, html: String, kind: ReplyKind, line: String) {
        let (Some(acct), Some(cur), Some(target)) = (&self.account, &self.current, self.thread.last()) else { return };
        let Some(parent) = self.reply.widget().root().and_downcast::<relm4::gtk::Window>() else { return };

        let (base_to, base_cc) = mail::recipients(kind, &acct.email, target);
        let (to, cc) = line::parse(&line, &base_cc).unwrap_or((base_to, base_cc));
        let (html, _) = final_body(&html);
        compose::open_with(&parent, Prefill { html, to, cc, subject: mail::reply_subject(&cur.subject) });
    }
}

#[cfg(test)]
#[path = "send_tests.rs"]
mod tests;
