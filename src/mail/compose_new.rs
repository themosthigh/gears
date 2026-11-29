//! A message that starts a conversation: no parent, no references. Pure.

use super::{OutFile, Outgoing};
use crate::compose::check::{Parsed, clean_subject};

/// The message `from` sends to `to`: a fresh conversation with `message_id`.
// NOTE: `html` must already be sanitized (`compose::html_out::sanitize_outgoing`)
// and `plain` is its text twin (`compose::plain::to_plain`); the subject is
// cleaned here, the addresses were parsed by `compose::check::parse_fields`.
pub fn new_message(from: &str, to: Parsed, subject: &str, plain: &str, html: String, files: Vec<OutFile>, message_id: String) -> Outgoing {
    Outgoing {
        from: from.to_string(),
        to: to.to,
        cc: to.cc,
        bcc: to.bcc,
        subject: clean_subject(subject),
        body: plain.trim_end().to_string(),
        html: Some(html),
        attachments: files,
        in_reply_to: None,
        references: Vec::new(),
        message_id,
        thread_of: None,
    }
}

#[cfg(test)]
#[path = "compose_new_tests.rs"]
mod tests;
