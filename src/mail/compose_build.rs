//! `Outgoing` to RFC 5322 bytes. Pure: no network, no clock besides the Date
//! header lettre stamps. A message is one text/plain part, or multipart/alternative
//! (text then HTML) when an HTML body is set; with attachments that part
//! becomes the first of a multipart/mixed, the files following in order.

use std::str::FromStr;

use lettre::Address;
use lettre::address::Envelope;
use lettre::message::Body;
use lettre::message::header::{ContentTransferEncoding, ContentType};
use lettre::message::{Attachment, Mailbox, Message, MultiPart, SinglePart};

use super::{MailError, OutFile, Outgoing};
use crate::compose::attachments::{LIMIT_BYTES, encoded_size};
use crate::compose::mime::clean_filename;

/// A message ready for the wire: who it is for and the bytes to hand over.
pub struct Built {
    pub envelope: Envelope,
    /// Headers and body with CRLF line ends, exactly what the server gets.
    pub raw: Vec<u8>,
}

/// Header values must stay on one line.
// WARN: a CR or LF inside a value would end the header and let its author
// write new ones (Bcc, a second Subject, ...). Every value passes through
// here, whatever lettre does after.
fn clean(value: &str) -> String {
    value.chars().filter(|c| !matches!(c, '\r' | '\n' | '\0')).collect()
}

/// A message id as it appears inside `<...>`.
fn id(value: &str) -> String {
    clean(value).chars().filter(|c| !c.is_whitespace() && !matches!(c, '<' | '>')).collect()
}

fn address(value: &str) -> Result<Address, MailError> {
    Address::from_str(clean(value).trim()).map_err(|_| MailError::Invalid("an address is not valid"))
}

fn mailbox(value: &str) -> Result<Mailbox, MailError> {
    Ok(Mailbox::new(None, address(value)?))
}

pub fn build(out: &Outgoing) -> Result<Built, MailError> {
    if out.to.is_empty() && out.cc.is_empty() && out.bcc.is_empty() {
        return Err(MailError::Invalid("there is nobody to send it to"));
    }
    let message_id = id(&out.message_id);
    if message_id.is_empty() {
        return Err(MailError::Invalid("the message has no id"));
    }

    let mut b = Message::builder().from(mailbox(&out.from)?).subject(clean(&out.subject)).message_id(Some(format!("<{message_id}>")));
    for a in &out.to {
        b = b.to(mailbox(a)?);
    }
    for a in &out.cc {
        b = b.cc(mailbox(a)?);
    }

    // Threading: In-Reply-To names the parent, References the whole chain.
    if let Some(parent) = out.in_reply_to.as_deref().map(id).filter(|p| !p.is_empty()) {
        b = b.in_reply_to(format!("<{parent}>"));
    }
    let chain: Vec<String> = out.references.iter().map(|r| id(r)).filter(|r| !r.is_empty()).map(|r| format!("<{r}>")).collect();
    if !chain.is_empty() {
        b = b.references(chain.join(" "));
    }

    // NOTE: Bcc is deliberately not a header; only the envelope knows it.
    let rcpts = out.envelope_to().into_iter().map(address).collect::<Result<Vec<_>, _>>()?;
    let envelope = Envelope::new(Some(address(&out.from)?), rcpts).map_err(|_| MailError::Invalid("the recipients are not valid"))?;

    let b = b.envelope(envelope.clone());
    // NOTE: the HTML is trusted to be sanitized by the caller; the text
    // part is what plain-text readers and search see.
    let html = out.html.as_deref().filter(|h| !h.trim().is_empty());
    let alternative = |h: &str| MultiPart::alternative_plain_html(out.body.clone(), h.to_string());
    let built = match (out.attachments.is_empty(), html) {
        (true, Some(h)) => b.multipart(alternative(h)),
        (true, None) => b.header(ContentType::TEXT_PLAIN).body(out.body.clone()),
        (false, Some(h)) => b.multipart(with_files(MultiPart::mixed().multipart(alternative(h)), &out.attachments)?),
        (false, None) => b.multipart(with_files(MultiPart::mixed().singlepart(SinglePart::plain(out.body.clone())), &out.attachments)?),
    };
    let message = built.map_err(|_| MailError::Invalid("the message could not be built"))?;
    Ok(Built { envelope, raw: message.formatted() })
}

/// `mixed` (which already holds the text part) plus each file, in the order given.
// WARN: the name is cleaned here whatever the caller did, and lettre encodes
// non-ASCII names (RFC 2231), so a name can neither end the header nor lie.
fn with_files(mut mixed: MultiPart, files: &[OutFile]) -> Result<MultiPart, MailError> {
    let total: u64 = files.iter().map(|f| encoded_size(f.bytes.len() as u64)).sum();
    if total > LIMIT_BYTES {
        return Err(MailError::Invalid("the attachments are too large"));
    }

    for f in files {
        if f.bytes.is_empty() {
            return Err(MailError::Invalid("an attachment was not read"));
        }
        let kind = ContentType::parse(clean(&f.mime).trim()).unwrap_or_else(|_| ContentType::parse("application/octet-stream").expect("a valid type"));
        // NOTE: always base64, which is what `encoded_size` budgets for; lettre's own
        // pick could be quoted-printable and size the part differently.
        let body = Body::new_with_encoding(f.bytes.clone(), ContentTransferEncoding::Base64).map_err(|_| MailError::Invalid("an attachment could not be encoded"))?;
        mixed = mixed.singlepart(Attachment::new(clean_filename(&f.name)).body(body, kind));
    }
    Ok(mixed)
}

#[cfg(test)]
#[path = "compose_build_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "compose_build_files_tests.rs"]
mod files_tests;
