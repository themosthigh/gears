// DUMMY
//! Opening one message together with its Gmail conversation.

use super::body;
use super::parts;
use super::pool::Ctx;
use super::session::FetchItems;
use super::summary::split_id;
use super::threads::{self, MAX_THREAD};
use crate::mail::{MailError, Message};

pub async fn message(mut c: Ctx<'_>, id: &str, me: &str) -> Result<Message, MailError> {
    let (mailbox, uid) = split_id(id).ok_or(MailError::NotFound)?;

    // First only the Gmail ids: they say which conversation this belongs to.
    c.session.examine(mailbox, false).await?;
    let opened = c.session.uid_fetch(&[uid], FetchItems::Ids).await?.pop().ok_or(MailError::NotFound)?;

    // The conversation lives in All Mail: every label points at the same messages.
    let mut members: Vec<threads::Member> = Vec::new();
    if let Some(thrid) = opened.thrid {
        let all_mail = c.folder_map().await?.all_mail;
        c.session.examine(&all_mail, false).await?;

        let all = c.session.thread_members(&[thrid]).await?.remove(&thrid).unwrap_or_default();
        // Long conversations are cut to their newest messages.
        let newest = &all[all.len().saturating_sub(MAX_THREAD)..];
        members = c.session.uid_fetch(newest, FetchItems::Full).await?.into_iter().map(|m| (m, all_mail.clone())).collect();
    }

    // Spam and Trash are outside All Mail: fetch the message where it is.
    let mut opened_full = members.iter().find(|(m, _)| m.msgid.is_some() && m.msgid == opened.msgid).map(|(m, _)| m.clone());
    if opened_full.is_none() {
        c.session.examine(mailbox, false).await?;
        let full = c.session.uid_fetch(&[uid], FetchItems::Full).await?.pop().ok_or(MailError::NotFound)?;
        members.push((full.clone(), mailbox.to_string()));
        opened_full = Some(full);
    }
    let opened_full = opened_full.expect("set above");

    let (ordered, at) = threads::order(members, &opened_full);
    let thread = ordered.iter().map(|(m, origin)| body::thread_message(m, origin, me)).collect();
    Ok(body::assemble(&opened_full, id, thread, at, me))
}

/// Bytes of one part. Re-reads the whole message with `BODY.PEEK[]` (so the
/// \Seen flag stays untouched) and decodes the part locally.
// NOTE: a section fetch would move fewer bytes, but needs IMAP section paths
// that the parsed part ids do not give; attachments are opened rarely.
pub async fn attachment(c: Ctx<'_>, id: &str, part: &str) -> Result<Vec<u8>, MailError> {
    let (mailbox, uid) = split_id(id).ok_or(MailError::NotFound)?;

    c.session.examine(mailbox, false).await?;
    let full = c.session.uid_fetch(&[uid], FetchItems::Full).await?.pop().ok_or(MailError::NotFound)?;
    parts::part_bytes(&full.body, part).ok_or(MailError::NotFound)
}
