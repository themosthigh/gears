//! Plain data of a message on its way out. No protocol or widget types in
//! here; `compose_build` turns it into bytes and `smtp` delivers them.

use super::{OutFile, ThreadMessage};

/// Everything needed to send one message. Addresses are bare (`ana@x.io`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outgoing {
    pub from: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    /// Never written into the headers, only into the envelope.
    pub bcc: Vec<String>,
    pub subject: String,
    /// Plain text; always present, and the only part when `html` is `None`.
    pub body: String,
    /// Sanitized HTML alternative (`compose::html_out::sanitize_outgoing`).
    // NOTE: when set, the message goes out as multipart/alternative with
    // `body` as the text part.
    pub html: Option<String>,
    /// Files to attach; with any, the message is multipart/mixed around the
    /// text (or text + HTML) part. Read by `attach::load` before sending.
    pub attachments: Vec<OutFile>,
    /// Message-ID (no angle brackets) of the message being answered.
    pub in_reply_to: Option<String>,
    /// Ids (no angle brackets) of the whole conversation so far, oldest first.
    pub references: Vec<String>,
    /// Message-ID this message will carry, no angle brackets.
    // NOTE: chosen by the caller and reused by a retry, so a send that
    // half-worked cannot turn into two different messages.
    pub message_id: String,
    /// UI id of the message this answers; lets the cache file the sent copy
    /// under its conversation. Never sent anywhere.
    pub thread_of: Option<String>,
}

/// What the server accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub message_id: String,
}

impl Outgoing {
    /// Everyone the message is delivered to, Bcc included.
    pub fn envelope_to(&self) -> Vec<&str> {
        self.to.iter().chain(&self.cc).chain(&self.bcc).map(String::as_str).collect()
    }
}

/// A fresh Message-ID for `from`'s domain: unique enough that two messages
/// never share one, with nothing of the content in it.
pub fn new_message_id(from: &str) -> String {
    use std::hash::{BuildHasher, Hasher};

    // NOTE: RandomState is seeded per process from the OS, the clock covers the rest.
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    h.write_u128(now.as_nanos());
    let domain = from.rsplit_once('@').map_or("gears.invalid", |(_, d)| d);
    format!("gears-{:x}-{:x}@{domain}", now.as_secs(), h.finish())
}

/// "Re: x" once, however many times the subject was answered.
pub fn reply_subject(subject: &str) -> String {
    let s = subject.trim();
    if s.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("re:")) { s.to_string() } else { format!("Re: {s}") }
}

/// The thread entry shown for a message that was just sent.
// NOTE: its id is derived from the Message-ID, so a retry or a second
// delivery of the same message appends once (see `thread::append`).
pub fn sent_message(out: &Outgoing, date: String) -> ThreadMessage {
    let base = out.thread_of.as_deref().unwrap_or("sent");
    ThreadMessage {
        id: format!("{base}.sent-{}", out.message_id.split('@').next().unwrap_or_default()),
        from: "Me".into(),
        from_addr: out.from.clone(),
        to: out.to.join(", "),
        cc: out.cc.join(", "),
        date,
        body: out.body.trim().to_string(),
        is_me: true,
        rfc_id: Some(out.message_id.clone()),
        references: out.references.clone(),
        ..Default::default()
    }
}

#[cfg(test)]
#[path = "compose_tests.rs"]
mod tests;
