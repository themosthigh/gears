// DUMMY
//! Between the rows of the database and the plain types the UI renders.

use crate::ui::icons;
use super::models::{FolderRow, MessageRow, ThreadRow};
use crate::mail::{Folder, Message, MessageSummary, RemoteRow, list_parts, message_id};

/// Longest snippet stored, in characters.
pub const SNIPPET_MAX: usize = 240;

/// Gmail ids are u64 but the database holds i64: the bits are kept as they are.
pub fn to_db_id(v: u64) -> i64 {
    v as i64
}

#[cfg(test)]
pub fn from_db_id(v: i64) -> u64 {
    v as u64
}

pub fn row_from_remote(mailbox: &str, r: &RemoteRow) -> MessageRow {
    MessageRow {
        mailbox: mailbox.to_string(),
        uid: r.uid,
        thrid: r.thrid.map(to_db_id),
        msgid: r.msgid.map(to_db_id),
        internal_ts: r.internal,
        sender_name: r.from_name.clone(),
        sender_addr: r.from_addr.clone(),
        subject: r.subject.clone(),
        snippet: r.snippet.chars().take(SNIPPET_MAX).collect(),
        unread: r.unread,
        starred: r.starred,
    }
}

/// The list row. The day heading and time are not stored (they depend on the
/// time zone of the moment of reading), they are recomputed from `internal_ts`.
pub fn summary_of(row: &MessageRow, thread: Option<&ThreadRow>) -> MessageSummary {
    let (day, time) = list_parts(row.internal_ts);
    let first_name = row.sender_name.split_whitespace().next().unwrap_or(&row.sender_name).to_string();

    let (thread_count, participants) = match thread {
        Some(t) if t.count > 1 && !t.participants.is_empty() => (t.count as usize, t.participants.clone()),
        Some(t) => (t.count.max(1) as usize, first_name),
        None => (1, first_name),
    };

    MessageSummary {
        id: message_id(&row.mailbox, row.uid),
        from: row.sender_name.clone(),
        from_addr: row.sender_addr.clone(),
        subject: row.subject.clone(),
        day,
        time,
        snippet: row.snippet.clone(),
        starred: row.starred,
        unread: row.unread,
        thread_count,
        participants,
    }
}

/// Stored icon names map back to the static strings the sidebar wants.
///
/// NOTE: older caches stored `mail-inbox-symbolic` and `tag-symbolic`, which
/// Adwaita never shipped; they are migrated to the current names on read so
/// those folders stop rendering blank without a cache rebuild.
pub fn icon_name(stored: &str) -> &'static str {
    use icons::folder as f;
    const KNOWN: [&str; 10] = [
        f::ALL_MAIL, f::INBOX, f::TODAY, f::STARRED, f::SENT, f::DRAFTS, f::ARCHIVE, f::SPAM, f::TRASH, f::IMPORTANT,
    ];

    match stored {
        "mail-inbox-symbolic" => f::INBOX,
        "tag-symbolic" => f::LABEL,
        s => KNOWN.iter().find(|k| **k == s).copied().unwrap_or(f::LABEL),
    }
}

pub fn folder_of(row: &FolderRow) -> Folder {
    Folder { id: row.id.clone(), name: row.name.clone(), icon: icon_name(&row.icon), unread: row.unread }
}

pub fn folder_row(f: &Folder, mailbox: &str, position: usize) -> FolderRow {
    FolderRow {
        id: f.id.clone(),
        name: f.name.clone(),
        icon: f.icon.to_string(),
        mailbox: mailbox.to_string(),
        position: position as i64,
        unread: f.unread,
    }
}

pub fn payload_of(m: &Message) -> anyhow::Result<String> {
    Ok(serde_json::to_string(m)?)
}

pub fn message_from(payload: &str) -> anyhow::Result<Message> {
    Ok(serde_json::from_str(payload)?)
}
