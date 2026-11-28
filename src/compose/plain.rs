//! The text/plain alternative that goes next to the HTML body.

/// Wrap column for the plain-text part.
pub const WIDTH: usize = 78;

/// Renders sanitized outgoing HTML as readable text wrapped at [`WIDTH`].
// NOTE: links become numbered footnotes, so the URL is not lost in text.
pub fn to_plain(html: &str) -> String {
    let text = html2text::from_read(html.as_bytes(), WIDTH).unwrap_or_else(|_| strip_fallback(html));
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    lines.join("\n").trim().to_string()
}

/// Last resort when the renderer fails: drop everything between angle
/// brackets.
fn strip_fallback(html: &str) -> String {
    let (mut out, mut in_tag) = (String::new(), false);

    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }

    out
}

#[cfg(test)]
#[path = "plain_tests.rs"]
mod tests;
