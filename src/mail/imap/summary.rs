// DUMMY
//! List rows from partial fetches (envelope, a few headers, a body prefix).

use mail_parser::{Message, MessageParser, PartKind};

use super::dates;
use super::raw::RawFetch;
use super::snippet;
use crate::mail::MessageSummary;

/// Id of a message in the UI: the mailbox it was listed in and its UID.
/// The UID alone is not enough: UIDs only mean something inside one mailbox.
pub fn message_id(mailbox: &str, uid: u32) -> String {
    format!("{mailbox}#{uid}")
}

/// Splits a [`message_id`]; `None` for anything else.
pub fn split_id(id: &str) -> Option<(&str, u32)> {
    let (mailbox, uid) = id.rsplit_once('#')?;
    Some((mailbox, uid.parse().ok().filter(|u| *u != 0)?))
}

/// Display name and address of the first sender of a parsed message.
pub fn sender(m: &Message<'_>, f: &RawFetch) -> (String, String) {
    let parsed = m.from().and_then(|l| l.first()).map(|a| (a.name().map(str::to_string), a.address().map(str::to_string)));
    let (name, addr) = match parsed {
        Some((n, Some(a))) => (n, a),
        _ => match &f.env_from {
            Some(a) => (a.name.clone(), a.email.clone()),
            None => (None, String::new()),
        },
    };
    let shown = name.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| addr.split('@').next().unwrap_or("").to_string());
    (shown, addr)
}

/// First word of a display name, "me" for the account itself.
pub fn short_name(name: &str, addr: &str, me: &str) -> String {
    if addr.eq_ignore_ascii_case(me) {
        return "me".into();
    }
    name.split_whitespace().next().unwrap_or(name).to_string()
}

/// Everyone in a conversation, oldest first, once each: "Ana, me".
pub fn participants(senders: &[(String, String)], me: &str) -> String {
    let mut names: Vec<String> = Vec::new();
    for (name, addr) in senders {
        let n = short_name(name, addr, me);
        if !n.is_empty() && !names.contains(&n) {
            names.push(n);
        }
    }
    names.join(", ")
}

/// The text of the first body part, markup removed, as one short line.
fn preview(m: &Message<'_>) -> String {
    let Some(part) = m.text_body().next() else { return String::new() };
    let Some(text) = part.text() else { return String::new() };
    match part.kind() {
        PartKind::Html => snippet::one_line(&snippet::strip_tags(&text)),
        _ => snippet::one_line(&text),
    }
}

pub fn subject(m: &Message<'_>, f: &RawFetch) -> String {
    m.subject().map(str::to_string).or_else(|| f.env_subject.clone()).filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "(no subject)".into())
}

/// A row from a [`FetchItems::Summary`](super::session::FetchItems) answer.
/// Thread data is filled in afterwards.
pub fn summary(f: &RawFetch, mailbox: &str) -> MessageSummary {
    // The header block and the body prefix are parsed as one message, so the
    // Content-Type / Content-Transfer-Encoding headers decode the prefix.
    let mut raw = f.header.clone();
    while raw.ends_with(b"\r\n") {
        raw.truncate(raw.len() - 2);
    }
    raw.extend_from_slice(b"\r\n\r\n");
    raw.extend_from_slice(&f.text);

    let parsed = MessageParser::default().parse(&raw);
    from_parsed(parsed.as_ref(), f, mailbox, preview)
}

/// Shared by the list (partial message) and the reader (whole message).
pub fn from_parsed(
    m: Option<&Message<'_>>,
    f: &RawFetch,
    mailbox: &str,
    snippet_of: impl Fn(&Message<'_>) -> String,
) -> MessageSummary {
    let empty = MessageParser::default().parse(b"\r\n").unwrap_or_default();
    let m = m.unwrap_or(&empty);

    let (from, from_addr) = sender(m, f);
    let (day, time) = dates::list_parts(f.internal);

    MessageSummary {
        id: message_id(mailbox, f.uid),
        participants: short_name(&from, &from_addr, ""),
        from,
        from_addr,
        subject: subject(m, f),
        day,
        time,
        snippet: snippet_of(m),
        starred: f.flagged,
        unread: !f.seen,
        thread_count: 1,
    }
}

#[cfg(test)]
#[path = "summary_tests.rs"]
mod tests;
