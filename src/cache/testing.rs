// DUMMY
//! Test support: generated mail and a fake server. Faker data only.

use fake::Fake;
use fake::faker::internet::en::SafeEmail;
use fake::faker::lorem::en::{Sentence, Words};
use fake::faker::name::en::Name;

use crate::mail::RemoteRow;

/// A generated message with the given UID; unread and starred as asked.
pub fn remote_row(uid: u32, unread: bool, starred: bool) -> RemoteRow {
    let words: Vec<String> = Words(3..8).fake();
    RemoteRow {
        uid,
        thrid: Some(u64::from(uid) + 1_000),
        msgid: Some(u64::from(uid) + 9_000),
        internal: Some(1_700_000_000 + i64::from(uid) * 60),
        from_name: Name().fake(),
        from_addr: SafeEmail().fake(),
        subject: Sentence(2..6).fake(),
        snippet: words.join(" "),
        unread,
        starred,
    }
}

/// The reader id of a message, as the list builds it.
pub fn id_of(mailbox: &str, uid: u32) -> String {
    crate::mail::message_id(mailbox, uid)
}
