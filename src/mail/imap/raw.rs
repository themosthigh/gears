// DUMMY
//! Raw FETCH / SEARCH plumbing. async-imap's `Fetch` hides `X-GM-THRID`, so
//! the responses are read directly and copied into owned plain structs.
//!
//! WARN: commands that reach `run_all` must come from the fixed templates in
//! `session.rs`; this module never builds a command from user input.

use async_imap::imap_proto::{AttributeValue, MailboxDatum, MessageSection, Response, ResponseCode, SectionPath, Status, UidSetMember};
use chrono::DateTime;

use super::errors;
use super::transport::RawSession;
use crate::mail::MailError;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawAddr {
    pub name: Option<String>,
    pub email: String,
}

/// Everything the listing and the reader take from one FETCH response.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawFetch {
    pub uid: u32,
    pub seen: bool,
    pub flagged: bool,
    pub draft: bool,
    /// Gmail conversation id.
    pub thrid: Option<u64>,
    /// Gmail message id, stable across the labels a message sits under.
    pub msgid: Option<u64>,
    /// INTERNALDATE as a unix timestamp.
    pub internal: Option<i64>,
    /// ENVELOPE, used only when the header block cannot be parsed.
    pub env_subject: Option<String>,
    pub env_from: Option<RawAddr>,
    /// `BODY[HEADER.FIELDS (...)]`
    pub header: Vec<u8>,
    /// `BODY[TEXT]<0>`: the start of the body, for the snippet.
    pub text: Vec<u8>,
    /// `BODY[]`: the whole message.
    pub body: Vec<u8>,
}

fn lossy(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Copies a FETCH response; other responses give `None`.
pub fn parse_fetch(r: &Response<'_>) -> Option<RawFetch> {
    let Response::Fetch(_, attrs) = r else { return None };
    let mut f = RawFetch::default();

    for a in attrs {
        match a {
            AttributeValue::Uid(u) => f.uid = *u,
            AttributeValue::Flags(flags) => {
                f.seen = flags.iter().any(|x| x.eq_ignore_ascii_case("\\Seen"));
                f.flagged = flags.iter().any(|x| x.eq_ignore_ascii_case("\\Flagged"));
                f.draft = flags.iter().any(|x| x.eq_ignore_ascii_case("\\Draft"));
            }
            AttributeValue::GmailThrId(t) => f.thrid = Some(*t),
            AttributeValue::GmailMsgId(m) => f.msgid = Some(*m),
            AttributeValue::InternalDate(d) => {
                f.internal = DateTime::parse_from_str(d.trim(), "%d-%b-%Y %H:%M:%S %z").ok().map(|d| d.timestamp());
            }
            AttributeValue::Envelope(e) => {
                f.env_subject = e.subject.as_deref().map(lossy);
                f.env_from = e.from.as_ref().and_then(|v| v.first()).map(|a| {
                    let part = |x: &Option<std::borrow::Cow<'_, [u8]>>| x.as_deref().map(lossy).unwrap_or_default();
                    RawAddr {
                        name: a.name.as_deref().map(lossy),
                        email: format!("{}@{}", part(&a.mailbox), part(&a.host)),
                    }
                });
            }
            AttributeValue::BodySection { section, data: Some(d), .. } => match section {
                None => f.body = d.to_vec(),
                Some(SectionPath::Full(MessageSection::Header)) => f.header = d.to_vec(),
                Some(SectionPath::Full(MessageSection::Text)) => f.text = d.to_vec(),
                _ => {}
            },
            _ => {}
        }
    }
    (f.uid != 0).then_some(f)
}

/// UIDs of an untagged SEARCH response.
pub fn parse_search(r: &Response<'_>) -> Option<Vec<u32>> {
    match r {
        Response::MailboxData(MailboxDatum::Search(ids)) => Some(ids.clone()),
        _ => None,
    }
}

/// An untagged response worth keeping.
#[derive(Debug)]
pub enum Item {
    Fetch(RawFetch),
    Search(Vec<u32>),
    /// (old UID, new UID) pairs of a COPYUID response code.
    CopyUid(Vec<(u32, u32)>),
}

fn expand(set: &[UidSetMember]) -> Vec<u32> {
    set.iter()
        .flat_map(|m| match m {
            UidSetMember::Uid(u) => *u..=*u,
            UidSetMember::UidRange(r) => r.clone(),
        })
        .collect()
}

/// The COPYUID of a response code, as pairs; the two sets are parallel.
pub fn copy_uid(code: &Option<ResponseCode<'_>>) -> Option<Vec<(u32, u32)>> {
    let Some(ResponseCode::CopyUid(_, from, to)) = code else { return None };
    Some(expand(from).into_iter().zip(expand(to)).collect())
}

/// Sends every command first, then reads until each has its tagged answer
/// (pipelining: one round trip however many commands). Returns the untagged
/// responses seen before each answer.
pub async fn run_all(s: &mut RawSession, cmds: &[String]) -> Result<Vec<Vec<Item>>, MailError> {
    let mut tags = Vec::with_capacity(cmds.len());
    for c in cmds {
        tags.push(s.run_command(c).await.map_err(errors::from_imap)?);
    }

    let mut out = Vec::with_capacity(cmds.len());
    for tag in &tags {
        let mut untagged = Vec::new();
        loop {
            let r = s
                .read_response()
                .await
                .map_err(|e| MailError::Network(e.to_string()))?
                .ok_or_else(|| MailError::Network("the connection was lost".into()))?;

            if let Response::Data { code, .. } = r.parsed()
                && let Some(pairs) = copy_uid(code)
            {
                untagged.push(Item::CopyUid(pairs));
            }
            if let Response::Done { tag: t, status, information, code } = r.parsed() {
                if t != tag {
                    continue;
                }
                if let Some(pairs) = copy_uid(code) {
                    untagged.push(Item::CopyUid(pairs));
                }
                if *status != Status::Ok {
                    return Err(errors::from_server_text(information.as_deref().unwrap_or("")));
                }
                break;
            }
            if let Some(f) = parse_fetch(r.parsed()) {
                untagged.push(Item::Fetch(f));
            } else if let Some(ids) = parse_search(r.parsed()) {
                untagged.push(Item::Search(ids));
            }
        }
        out.push(untagged);
    }
    Ok(out)
}

#[cfg(test)]
#[path = "raw_tests.rs"]
mod tests;
