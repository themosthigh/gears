//! MIME parts the reader needs besides the plain text: the HTML body and the
//! file parts (attachments and inline images), as metadata or as bytes.

use mail_parser::{Message, MessagePart, MessageParser, PartKind};

use crate::mail::Attachment;

/// HTML of the message when it has a real `text/html` part. Plain-text-only
/// messages return `None` so the reader keeps its native text rendering.
pub fn html_body(m: &Message<'_>) -> Option<String> {
    let parts: Vec<String> = m
        .html_body()
        .filter(|p| matches!(p.kind(), PartKind::Html))
        .filter_map(|p| p.text())
        .map(|t| t.into_owned())
        .filter(|t| !t.trim().is_empty())
        .collect();
    if parts.is_empty() { None } else { Some(parts.join("\n")) }
}

/// A part the user may want as a file, or that the HTML references by `cid:`.
/// Text bodies and containers are never files.
fn is_file(p: &MessagePart<'_>) -> bool {
    !p.is_multipart() && (p.is_attachment() || (p.in_html_body() && !p.is_text()))
}

fn describe(p: &MessagePart<'_>) -> Attachment {
    let mime = p
        .content_type()
        .map(|c| format!("{}/{}", c.ctype(), c.subtype().unwrap_or("octet-stream")).to_ascii_lowercase())
        .unwrap_or_else(|| "application/octet-stream".into());
    let content_id = p.content_id().map(|c| c.trim_matches(['<', '>']).to_string()).filter(|c| !c.is_empty());

    // NOTE: an explicit `Content-Disposition: attachment` wins over a
    // Content-ID, so such a part stays a chip even if the HTML cites it.
    let forced_download = p.content_disposition().is_some_and(|d| d.is_attachment());

    Attachment {
        id: p.id().to_string(),
        filename: p.attachment_name().map(str::to_string).unwrap_or_default(),
        mime,
        size: p.decoded_len() as u64,
        inline: content_id.is_some() && !forced_download,
        content_id,
    }
}

/// Metadata of every file part, in message order. Bytes are not copied.
pub fn attachments(m: &Message<'_>) -> Vec<Attachment> {
    m.parts().filter(is_file).map(|p| describe(&p)).collect()
}

/// Decoded bytes of the part `id` (an [`Attachment::id`]) of a raw message.
pub fn part_bytes(raw: &[u8], id: &str) -> Option<Vec<u8>> {
    let id: u32 = id.parse().ok()?;
    let m = MessageParser::default().parse(raw)?;
    let part = m.part(id)?;
    is_file(&part).then(|| part.decoded().into_owned())
}

#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
