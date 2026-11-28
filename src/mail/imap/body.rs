// DUMMY
//! Whole messages for the reader: MIME to plain text, attachments as a list.

use mail_parser::{Message, MessageParser, PartKind};

use super::raw::RawFetch;
use super::dates;
use super::summary::{self, message_id};
use crate::mail::{Message as Mail, ThreadMessage};

/// Text width used when converting HTML; the reader wraps lines itself, so
/// this only needs to be wide enough not to add line breaks.
const HTML_WIDTH: usize = 1000;

/// The readable text of a message. Prefers a real text/plain part and only
/// converts HTML when that is all there is.
// TODO: render HTML properly (and inline images) once there is a web view.
pub fn plain_text(m: &Message<'_>) -> String {
    let mut blocks = Vec::new();
    for part in m.text_body() {
        let Some(text) = part.text() else { continue };
        let text = match part.kind() {
            PartKind::Html => html2text::from_read(text.as_bytes(), HTML_WIDTH).unwrap_or_else(|_| text.to_string()),
            _ => text.to_string(),
        };
        blocks.push(text.replace("\r\n", "\n").trim().to_string());
    }
    blocks.retain(|b| !b.is_empty());
    blocks.join("\n\n")
}

fn size(bytes: usize) -> String {
    match bytes {
        0..=1023 => format!("{bytes} B"),
        1024..=1_048_575 => format!("{} KB", bytes / 1024),
        _ => format!("{:.1} MB", bytes as f64 / 1_048_576.0),
    }
}

/// "Attachments: a.pdf (12 KB), b.png (3 KB)", or empty.
// TODO: attachments are only listed; downloading them needs a save dialog.
pub fn attachment_line(m: &Message<'_>) -> String {
    let list: Vec<String> = m
        .attachments()
        .map(|a| format!("{} ({})", a.attachment_name().unwrap_or("attachment"), size(a.decoded_len())))
        .collect();
    if list.is_empty() { String::new() } else { format!("Attachments: {}", list.join(", ")) }
}

fn addresses(m: &Message<'_>) -> String {
    let list: Vec<String> = m
        .to()
        .map(|l| l.mailboxes().filter_map(|a| a.address().map(str::to_string)).collect())
        .unwrap_or_default();
    list.join(", ")
}

/// One message of a conversation. `me` is the account's address.
pub fn thread_message(f: &RawFetch, mailbox: &str, me: &str) -> ThreadMessage {
    let parsed = MessageParser::default().parse(&f.body);
    let m = parsed.as_ref();

    let (from, from_addr) = m.map(|m| summary::sender(m, f)).unwrap_or_default();
    let stamp = m.and_then(|m| m.date()).map(|d| d.to_timestamp()).or(f.internal);

    let mut body = m.map(plain_text).unwrap_or_default();
    if let Some(line) = m.map(attachment_line).filter(|l| !l.is_empty()) {
        body = if body.is_empty() { line } else { format!("{body}\n\n{line}") };
    }

    ThreadMessage {
        id: message_id(mailbox, f.uid),
        is_me: from_addr.eq_ignore_ascii_case(me),
        to: m.map(addresses).unwrap_or_default(),
        date: dates::full(stamp),
        from,
        from_addr,
        body,
    }
}

/// The reader's message. `opened` is the full fetch of the message the user
/// clicked, `id` the id of its list row, `thread` the conversation (oldest
/// first) and `at` the index of the opened message in it.
pub fn assemble(opened: &RawFetch, id: &str, thread: Vec<ThreadMessage>, at: usize, me: &str) -> Mail {
    let parsed = MessageParser::default().parse(&opened.body);
    let mailbox = id.rsplit_once('#').map_or(id, |(m, _)| m);
    let mut summary = summary::from_parsed(parsed.as_ref(), opened, mailbox, |m| super::snippet::one_line(&plain_text(m)));

    let senders: Vec<(String, String)> = thread.iter().map(|t| (t.from.clone(), t.from_addr.clone())).collect();
    summary.id = id.to_string();
    summary.thread_count = thread.len().max(1);
    summary.participants = summary::participants(&senders, me);

    let shown = thread.get(at).cloned();
    Mail {
        to: shown.as_ref().map(|t| t.to.clone()).unwrap_or_default(),
        body: shown.map(|t| t.body).unwrap_or_default(),
        summary,
        thread,
    }
}

#[cfg(test)]
#[path = "body_tests.rs"]
mod tests;
