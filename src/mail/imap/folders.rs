// DUMMY
//! Gmail mailboxes as sidebar folders, and the view id -> mailbox mapping.
//!
//! Ids the UI already understands: smart views (`all`, `inbox`, `today`,
//! `starred`) and `sent`, `drafts`, `archive`, `spam`, `trash`. Gmail labels
//! show up as IMAP mailboxes and get `mb:<raw name>`, so a label called
//! "trash" cannot be mistaken for the real one.

use crate::ui::icons;
use super::session::{ListEntry, Special};
use crate::mail::{Folder, MailError};

/// Smart views, in sidebar order: (id, name, icon).
const SMART: [(&str, &str, &str); 4] = [
    ("all", "All Mail", icons::folder::ALL_MAIL),
    ("inbox", "Inbox", icons::folder::INBOX),
    ("today", "Today", icons::folder::TODAY),
    ("starred", "Starred", icons::folder::STARRED),
];

/// The Gmail name of All Mail, used when LIST does not flag one (\All).
const DEFAULT_ALL_MAIL: &str = "[Gmail]/All Mail";

const DEFAULT_TRASH: &str = "[Gmail]/Trash";
const DEFAULT_SPAM: &str = "[Gmail]/Spam";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub icon: &'static str,
    /// Raw mailbox name for EXAMINE / STATUS.
    pub mailbox: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FolderMap {
    pub all_mail: String,
    /// Special-use roles (RFC 6154), with Gmail's names when LIST flags none.
    pub trash: String,
    pub spam: String,
    pub entries: Vec<Entry>,
}

/// Where a view lives and what narrows it down.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub mailbox: String,
    /// Search keys (already valid IMAP) that select the view inside it.
    pub criteria: Vec<String>,
}

fn named(special: Special) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match special {
        Special::Sent => ("sent", "Sent", icons::folder::SENT),
        Special::Drafts => ("drafts", "Drafts", icons::folder::DRAFTS),
        Special::Archive => ("archive", "Archive", icons::folder::ARCHIVE),
        Special::Junk => ("spam", "Spam", icons::folder::SPAM),
        Special::Trash => ("trash", "Trash", icons::folder::TRASH),
        Special::Important => ("important", "Important", icons::folder::IMPORTANT),
        _ => return None,
    })
}

/// Sort position of special folders; labels follow alphabetically.
fn rank(id: &str) -> usize {
    ["sent", "drafts", "important", "archive", "spam", "trash"].iter().position(|x| *x == id).unwrap_or(6)
}

pub fn build(list: &[ListEntry]) -> FolderMap {
    let all_mail = list.iter().find(|e| e.special == Special::All).map_or(DEFAULT_ALL_MAIL, |e| e.name.as_str());
    let mut entries = Vec::new();

    for e in list.iter().filter(|e| e.selectable) {
        // INBOX, All Mail and Starred are smart views already.
        if e.name.eq_ignore_ascii_case("INBOX") || matches!(e.special, Special::All | Special::Flagged) {
            continue;
        }
        entries.push(match named(e.special) {
            Some((id, name, icon)) => Entry { id: id.into(), name: name.into(), icon, mailbox: e.name.clone() },
            None => Entry {
                id: format!("mb:{}", e.name),
                name: decode_utf7(&e.name),
                icon: icons::folder::LABEL,
                mailbox: e.name.clone(),
            },
        });
    }
    entries.sort_by_cached_key(|e| (rank(&e.id), e.name.to_lowercase()));
    let role = |id: &str, default: &str| entries.iter().find(|e| e.id == id).map_or(default, |e| e.mailbox.as_str()).to_string();
    FolderMap { all_mail: all_mail.to_string(), trash: role("trash", DEFAULT_TRASH), spam: role("spam", DEFAULT_SPAM), entries }
}

/// Search key of the virtual Archive view, in Gmail's own syntax (what its web
/// UI runs). NOTE: searching `X-GM-LABELS "\\Inbox"` was unreliable for system
/// labels, so the view is expressed as a Gmail search instead.
const ARCHIVED: &str = r#"X-GM-RAW "-in:inbox -in:sent -in:drafts""#;

impl FolderMap {
    fn has_archive_folder(&self) -> bool {
        self.entries.iter().any(|e| e.id == "archive")
    }

    /// Smart views, then folders; unread counts arrive separately.
    pub fn folders(&self) -> Vec<Folder> {
        let smart = SMART.iter().map(|&(id, name, icon)| (id, name, icon));
        let rest = self.entries.iter().map(|e| (e.id.as_str(), e.name.as_str(), e.icon));
        // NOTE: Gmail has no Archive folder: archived mail is only in All Mail, so
        // the view is virtual. An account that does flag one keeps its real folder.
        let archive = (!self.has_archive_folder()).then_some(("archive", "Archive", icons::folder::ARCHIVE));
        smart.chain(archive).chain(rest).map(|(id, name, icon)| Folder { id: id.into(), name: name.into(), icon, unread: 0 }).collect()
    }

    /// Mailbox and search keys of a view. `since` is today's date as IMAP
    /// writes it (`28-Nov-2026`), in local time.
    pub fn resolve(&self, view: &str, since: &str) -> Result<Target, MailError> {
        let (mailbox, criteria) = match view {
            "all" => (self.all_mail.clone(), vec![]),
            "inbox" => ("INBOX".to_string(), vec![]),
            "today" => (self.all_mail.clone(), vec![format!("SINCE {since}")]),
            "starred" => (self.all_mail.clone(), vec!["FLAGGED".to_string()]),
            // Archived = in All Mail, but not in the Inbox (nor only sent or a draft).
            "archive" if !self.has_archive_folder() => (self.all_mail.clone(), vec![ARCHIVED.to_string()]),
            id => (self.entries.iter().find(|e| e.id == id).ok_or(MailError::NotFound)?.mailbox.clone(), vec![]),
        };
        Ok(Target { mailbox, criteria })
    }

    /// Where a move lands: a view or folder id, or else a raw mailbox name
    /// (what an Undo carries, since it knows the mailbox a message came from).
    pub fn target(&self, id_or_mailbox: &str) -> Option<String> {
        match id_or_mailbox {
            // NOTE: the roles resolve even when the account's LIST left their folder out.
            "trash" => return Some(self.trash.clone()),
            "spam" => return Some(self.spam.clone()),
            "archive" => return Some(self.all_mail.clone()),
            _ => {}
        }
        if let Some(m) = self.mailbox_of(id_or_mailbox) {
            return Some(m);
        }
        let known = [self.all_mail.as_str(), self.trash.as_str(), self.spam.as_str()];
        let raw = known.into_iter().chain(self.entries.iter().map(|e| e.mailbox.as_str()));
        raw.chain(["INBOX"]).find(|m| m.eq_ignore_ascii_case(id_or_mailbox)).map(str::to_string)
    }

    /// Mailbox name behind a sidebar id, for STATUS.
    pub fn mailbox_of(&self, id: &str) -> Option<String> {
        self.resolve(id, "").ok().filter(|t| t.criteria.is_empty()).map(|t| t.mailbox)
    }
}

/// IMAP "modified UTF-7" (RFC 3501 5.1.3) to text; undecodable runs stay as is.
pub fn decode_utf7(name: &str) -> String {
    let mut out = String::new();
    let mut rest = name;

    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let Some(len) = rest[start..].find('-') else {
            // No end marker: keep the rest as it is.
            out.push_str(&rest[start..]);
            return out;
        };
        let run = &rest[start + 1..start + len];

        if run.is_empty() {
            out.push('&');
        } else {
            match decode_run(run) {
                Some(s) => out.push_str(&s),
                None => out.push_str(&rest[start..=start + len]),
            }
        }
        rest = &rest[start + len + 1..];
    }
    out.push_str(rest);
    out
}

/// Base64 (with `,` for `/`) of UTF-16BE.
fn decode_run(run: &str) -> Option<String> {
    use base64::Engine;
    let b64 = run.replace(',', "/");
    let bytes = base64::engine::general_purpose::STANDARD_NO_PAD.decode(b64.trim_end_matches('=')).ok()?;
    let (pairs, _) = bytes.as_chunks::<2>();
    let units: Vec<u16> = pairs.iter().map(|c| u16::from_be_bytes(*c)).collect();
    String::from_utf16(&units).ok()
}

#[cfg(test)]
#[path = "folders_tests.rs"]
mod tests;
