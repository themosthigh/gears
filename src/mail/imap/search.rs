// DUMMY
//! Builds UID SEARCH criteria from a view, the list filter and the search box.
//!
//! WARN: the search text comes straight from the user. It is only ever sent
//! as one quoted string (see [`quote`]); never splice it into a command any
//! other way.

use crate::mail::{Filter, MailQuery};

/// How the search text is matched on the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextMode {
    /// Gmail's own search syntax (`from:`, `has:attachment`, `label:` ...).
    GmailRaw,
    /// Plain IMAP TEXT, for when the server rejects `X-GM-RAW`.
    Text,
}

/// An IMAP quoted string: `"` and `\` are escaped, and line breaks (which
/// cannot appear in one) become spaces so the text cannot end the command.
pub fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\r' | '\n' | '\0' => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The criteria after `UID SEARCH`. `view` are the keys that select the view
/// (e.g. `FLAGGED` for Starred); the filter and the text narrow it further.
pub fn criteria(view: &[String], q: &MailQuery, mode: TextMode) -> String {
    let mut keys: Vec<String> = view.to_vec();

    match q.filter {
        Filter::All => {}
        Filter::Read => keys.push("SEEN".into()),
        Filter::Unread => keys.push("UNSEEN".into()),
        Filter::Starred => keys.push("FLAGGED".into()),
    }

    let text = q.text.trim();
    let mut prefix = "";
    if !text.is_empty() {
        match mode {
            TextMode::GmailRaw => keys.push(format!("X-GM-RAW {}", quote(text))),
            TextMode::Text => {
                if !text.is_ascii() {
                    // RFC 3501: non-ASCII search text needs a declared charset.
                    prefix = "CHARSET UTF-8 ";
                }
                keys.push(format!("TEXT {}", quote(text)));
            }
        }
    }

    if keys.is_empty() {
        keys.push("ALL".into());
    }
    format!("{prefix}{}", keys.join(" "))
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
