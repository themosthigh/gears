//! The quoted original that replies and forwards start with. Everything
//! inserted comes from a received message, so every piece is HTML-escaped.

/// Plain data about the message being answered.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Quoted {
    pub from_name: String,
    pub from_email: String,
    /// Already formatted for display by the caller.
    pub date: String,
    pub subject: String,
    /// Display form of the original recipients, for forwards.
    pub to: String,
    pub text: String,
}

pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());

    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }

    out
}

/// Escaped text with line breaks kept as `<br>`.
fn lines(text: &str) -> String {
    escape(&text.replace("\r\n", "\n").replace('\r', "\n")).replace('\n', "<br>")
}

fn sender(q: &Quoted) -> String {
    match (q.from_name.trim(), q.from_email.trim()) {
        ("", e) => e.to_string(),
        (n, "") => n.to_string(),
        (n, e) => format!("{n} <{e}>"),
    }
}

/// "On <date>, <sender> wrote:" as plain text (not escaped).
pub fn attribution(q: &Quoted) -> String {
    format!("On {}, {} wrote:", q.date.trim(), sender(q))
}

/// Attribution line plus the original inside a `<blockquote>`.
pub fn reply_block(q: &Quoted) -> String {
    format!("<div>{}</div><blockquote>{}</blockquote>", escape(&attribution(q)), lines(&q.text))
}

/// The reply editor's starting content: an empty line to type in, then the
/// original as one trailing `<blockquote>` that holds its own attribution.
/// The original's own HTML goes in when given, else its plain text.
// WARN: `original_html` is a received message's markup. It is only safe once
// the whole result passes `html_out::sanitize_outgoing`, which the editor does
// for everything it is given.
// NOTE: one top-level blockquote (not attribution beside it) so the editor
// can fold exactly this element and nothing the person typed.
pub fn reply_draft(q: &Quoted, original_html: Option<&str>) -> String {
    let body = match original_html.map(str::trim).filter(|h| !h.is_empty()) {
        Some(h) => h.to_string(),
        None => lines(&q.text),
    };
    format!("<p><br></p><blockquote><div>{}</div>{body}</blockquote>", escape(&attribution(q)))
}

/// Forward header (who, when, subject, to) followed by the original.
pub fn forward_block(q: &Quoted) -> String {
    format!(
        "<div>---------- Forwarded message ---------<br>From: {}<br>Date: {}<br>Subject: {}<br>To: {}</div><br>{}",
        escape(&sender(q)),
        escape(q.date.trim()),
        escape(&q.subject),
        escape(&q.to),
        lines(&q.text),
    )
}

#[cfg(test)]
#[path = "quote_tests.rs"]
mod tests;
