// DUMMY
//! Plain text previews: the first words of a message, without markup.

/// Longest snippet, in characters.
const MAX_CHARS: usize = 140;

/// Drops tags (and what sits inside `<style>` / `<script>`), decodes the
/// common entities. Tolerates truncated markup, which partial fetches give.
pub fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;

    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let after = &rest[open..];
        let lower: String = after.chars().take(7).collect::<String>().to_ascii_lowercase();

        // Skips whole blocks that are not text.
        let block = ["style", "script"].iter().find(|t| lower.starts_with(&format!("<{t}")));
        if let Some(t) = block {
            let end = after.to_ascii_lowercase().find(&format!("</{t}"));
            match end.and_then(|e| after[e..].find('>').map(|g| e + g + 1)) {
                Some(n) => rest = &after[n..],
                None => return finish(out),
            }
            continue;
        }
        match after.find('>') {
            Some(n) => {
                // Tags such as <br> and <p> still separate words.
                out.push(' ');
                rest = &after[n + 1..];
            }
            // Cut off in the middle of a tag.
            None => return finish(out),
        }
    }
    out.push_str(rest);
    finish(out)
}

fn finish(text: String) -> String {
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// One line of at most [`MAX_CHARS`] characters: whitespace collapsed,
/// `>` quote markers dropped.
pub fn one_line(text: &str) -> String {
    let words: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('>'))
        .flat_map(str::split_whitespace)
        .collect();
    let joined = words.join(" ");

    let mut it = joined.chars();
    let cut: String = it.by_ref().take(MAX_CHARS).collect();
    if it.next().is_some() { format!("{}...", cut.trim_end()) } else { cut }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_markup_and_entities() {
        assert_eq!(one_line(&strip_tags("<p>Fish &amp; <b>chips</b></p><br>now")), "Fish & chips now");
    }

    #[test]
    fn skips_style_and_script_blocks() {
        let html = "<style>p { color: red }</style><script>var a = '<b>';</script><p>Hello</p>";
        assert_eq!(one_line(&strip_tags(html)), "Hello");
    }

    #[test]
    fn survives_truncated_markup() {
        assert_eq!(one_line(&strip_tags("<p>Start of a long <a href=\"http://x.io/very/lo")), "Start of a long");
        assert_eq!(one_line(&strip_tags("<style>never closed")), "");
    }

    #[test]
    fn collapses_whitespace_drops_quotes_and_truncates() {
        assert_eq!(one_line("a  b\n\n c\n> quoted\nd"), "a b c d");
        let long = "word ".repeat(100);
        let s = one_line(&long);
        assert!(s.ends_with("...") && s.chars().count() <= MAX_CHARS + 3);
    }
}
