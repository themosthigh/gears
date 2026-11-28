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
