//! A small tokenizer for the HTML the composer handles. The input has always
//! been through `html_out::sanitize_outgoing` first, so it is well formed
//! (lower-case names, quoted attributes, escaped text); anything odd is
//! skipped rather than repaired.

#[derive(Debug, PartialEq, Eq)]
pub enum Tok {
    Open { name: String, attrs: Vec<(String, String)> },
    Close(String),
    Text(String),
}

/// Replaces the entities the sanitizer emits, plus numeric ones.
pub fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;

    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];

        let Some(end) = rest.find(';').filter(|e| *e <= 10) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ch = match &rest[1..end] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            n => n
                .strip_prefix('#')
                .and_then(|d| match d.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16).ok(),
                    None => d.parse().ok(),
                })
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }

    out.push_str(rest);
    out
}

/// Splits `html` into tags and text. Comments and doctypes are dropped.
pub fn tokens(html: &str) -> Vec<Tok> {
    let mut out = vec![];
    let mut rest = html;

    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            out.push(Tok::Text(decode(rest)));
            break;
        };
        if lt > 0 {
            out.push(Tok::Text(decode(&rest[..lt])));
        }
        rest = &rest[lt..];

        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |e| &after[e + 3..]);
            continue;
        }
        let Some(end) = tag_end(rest) else { break };
        if let Some(tok) = tag(&rest[1..end]) {
            out.push(tok);
        }
        rest = &rest[end + 1..];
    }

    out
}

/// Index of the `>` closing the tag at the start of `s`, skipping quoted values.
fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s.char_indices().skip(1) {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

fn tag(inner: &str) -> Option<Tok> {
    let inner = inner.trim().trim_end_matches('/').trim_end();

    if let Some(name) = inner.strip_prefix('/') {
        return Some(Tok::Close(name.trim().to_ascii_lowercase()));
    }
    if inner.starts_with('!') || inner.starts_with('?') || inner.is_empty() {
        return None;
    }

    let split = inner.find(char::is_whitespace).unwrap_or(inner.len());
    let (name, mut rest) = (inner[..split].to_ascii_lowercase(), inner[split..].trim_start());
    let mut attrs = vec![];

    while !rest.is_empty() {
        let key_end = rest.find(|c: char| c == '=' || c.is_whitespace()).unwrap_or(rest.len());
        let key = rest[..key_end].to_ascii_lowercase();
        rest = rest[key_end..].trim_start();

        let value = match rest.strip_prefix('=') {
            Some(v) => {
                let v = v.trim_start();
                let (val, after) = match v.chars().next() {
                    Some(q @ ('"' | '\'')) => {
                        let body = &v[1..];
                        let close = body.find(q).unwrap_or(body.len());
                        (&body[..close], body.get(close + 1..).unwrap_or(""))
                    }
                    _ => v.split_at(v.find(char::is_whitespace).unwrap_or(v.len())),
                };
                rest = after.trim_start();
                decode(val)
            }
            None => String::new(),
        };
        if !key.is_empty() {
            attrs.push((key, value));
        }
    }

    Some(Tok::Open { name, attrs })
}

#[cfg(test)]
#[path = "rich_tokens_tests.rs"]
mod tests;
