//! `Outgoing` to RFC 5322 bytes. Pure: no network, no clock besides the Date
//! header lettre stamps. A message is one text/plain part, or multipart/alternative
//! (text then HTML) when an HTML body is set. TODO(M4.5): attachments.

use std::str::FromStr;

use lettre::Address;
use lettre::address::Envelope;
use lettre::message::header::ContentType;
use lettre::message::{Mailbox, Message, MultiPart};

use super::{MailError, Outgoing};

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
    let built = match out.html.as_deref().filter(|h| !h.trim().is_empty()) {
        // NOTE: the HTML is trusted to be sanitized by the caller; the text
        // part is what plain-text readers and search see.
        Some(html) => b.multipart(MultiPart::alternative_plain_html(out.body.clone(), html.to_string())),
        None => b.header(ContentType::TEXT_PLAIN).body(out.body.clone()),
    };
    let message = built.map_err(|_| MailError::Invalid("the message could not be built"))?;
    Ok(Built { envelope, raw: message.formatted() })
}

#[cfg(test)]
#[path = "compose_build_tests.rs"]
mod tests;
