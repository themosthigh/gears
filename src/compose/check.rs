//! Rules of the new-message window that need no widget: parsing the three
//! recipient fields, the subject and why Send is or is not available.

use super::address;
use super::recipients::{Field, RecipientSet};

/// Shown in the title bar while the subject is empty.
pub const DEFAULT_TITLE: &str = "New message";

/// Bare addresses of a message ready to send, duplicates removed per field.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// No address in any field.
    NoRecipient,
    /// The first entry that is not a valid address, as typed.
    Invalid(String),
}

/// Parses the text of To, Cc and Bcc. Names (`Ana <a@x.io>`) are accepted but
/// only the address is kept, as in the reply line.
// NOTE: an address typed in To and again in Cc stays in To only, so nobody
// is addressed twice; Bcc yields to both for the same reason.
pub fn parse_fields(to: &str, cc: &str, bcc: &str) -> Result<Parsed, Problem> {
    let mut set = RecipientSet::default();
    for (field, text) in [(Field::To, to), (Field::Cc, cc), (Field::Bcc, bcc)] {
        set.add_text(field, text);
    }

    if let Some(bad) = set.invalid().first() {
        return Err(Problem::Invalid(bad.email.clone()));
    }
    if !set.has_recipient() {
        return Err(Problem::NoRecipient);
    }

    let emails = |f: Field| address::dedupe(set.field(f).clone()).into_iter().map(|a| a.email).collect::<Vec<_>>();
    let (to, mut cc, mut bcc) = (emails(Field::To), emails(Field::Cc), emails(Field::Bcc));
    let known = |list: &[String], a: &String| list.iter().any(|x| x.eq_ignore_ascii_case(a));

    cc.retain(|a| !known(&to, a));
    bcc.retain(|a| !known(&to, a) && !known(&cc, a));
    Ok(Parsed { to, cc, bcc })
}

/// Whether `text` holds an entry that is not a valid address (for flagging one field).
pub fn has_invalid(text: &str) -> bool {
    address::parse_list(text).iter().any(|a| !a.is_valid())
}

/// The subject as it goes into the header: one line, trimmed.
// WARN: a pasted subject may hold line breaks; they become spaces so no
// header can end early (the builder strips them again, this keeps the text).
pub fn clean_subject(raw: &str) -> String {
    let one_line: String = raw.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    one_line.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What the window is titled: the subject, or [`DEFAULT_TITLE`].
pub fn window_title(subject: &str) -> String {
    let s = clean_subject(subject);
    if s.is_empty() { DEFAULT_TITLE.into() } else { s }
}

/// Whether closing the window loses something worth asking about.
pub fn has_content(has_text: bool, attachments: usize, subject: &str) -> bool {
    has_text || attachments > 0 || !clean_subject(subject).is_empty()
}

/// Why Send is or is not available; the window shows `tip` on the button.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    Ready,
    Busy,
    NoRecipient,
    BadRecipient(String),
}

impl Gate {
    /// The most fundamental reason first: a send in flight, then recipients.
    pub fn of(busy: bool, recipients: &Result<Parsed, Problem>) -> Self {
        match (busy, recipients) {
            (true, _) => Self::Busy,
            (_, Err(Problem::NoRecipient)) => Self::NoRecipient,
            (_, Err(Problem::Invalid(a))) => Self::BadRecipient(a.clone()),
            (_, Ok(_)) => Self::Ready,
        }
    }

    pub fn can_send(&self) -> bool {
        *self == Self::Ready
    }

    pub fn tip(&self) -> String {
        match self {
            Self::Ready => "Send (Ctrl+Enter)".into(),
            Self::Busy => "Sending\u{2026}".into(),
            Self::NoRecipient => "Add a recipient first".into(),
            Self::BadRecipient(a) => format!("{a} is not a valid address"),
        }
    }
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
