//! A forgiving scanner for the sanitiser's output (well-formed, but it also
//! survives anything else). It cuts the markup into text, tags and raw
//! blocks; untouched pieces are copied back byte for byte, which is what
//! guarantees the transform never drops content.

use std::time::Instant;

#[derive(Debug)]
pub enum Tok<'a> {
    Text(&'a str),
    Tag(Tag<'a>),
    /// Comments, doctypes and script bodies: copied through, never read.
    Raw(&'a str),
    /// The body of a `<style>` element.
    Style(&'a str),
}

#[derive(Debug)]
pub struct Tag<'a> {
    pub raw: &'a str,
    /// Lowercase.
    pub name: String,
    pub closing: bool,
    pub attrs: Vec<(String, Option<String>)>,
    dirty: bool,
}

const VOID: [&str; 13] = ["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];

impl Tag<'_> {
    pub fn is_void(&self) -> bool {
        VOID.contains(&self.name.as_str()) || self.raw.ends_with("/>")
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == name).and_then(|(_, v)| v.as_deref())
    }

    /// Sets (or adds) an attribute; the tag is rebuilt on output.
    pub fn set(&mut self, name: &str, value: String) {
        match self.attrs.iter_mut().find(|(n, _)| n == name) {
            Some(a) => a.1 = Some(value),
            None => self.attrs.push((name.to_string(), Some(value))),
        }
        self.dirty = true;
    }

    pub fn write(&self, out: &mut String) {
        if !self.dirty {
            return out.push_str(self.raw);
        }
        out.push('<');
        out.push_str(&self.name);
        for (n, v) in &self.attrs {
            out.push(' ');
            out.push_str(n);
            if let Some(v) = v {
                out.push_str("=\"");
                out.push_str(&v.replace('"', "&quot;"));
                out.push('"');
            }
        }
        out.push('>');
    }
}

fn unescape(v: &str) -> String {
    v.replace("&quot;", "\"").replace("&#34;", "\"").replace("&#39;", "'").replace("&#x27;", "'")
}

/// Parses the tag starting at `html[at] == '<'`; returns it and where it ends.
fn parse_tag(html: &str, at: usize) -> Option<(Tag<'_>, usize)> {
    let b = html.as_bytes();
    let mut k = at + 1;
    let closing = b.get(k) == Some(&b'/');
    k += usize::from(closing);

    let start = k;
    while k < b.len() && (b[k].is_ascii_alphanumeric() || b[k] == b'-' || b[k] == b':') {
        k += 1;
    }
    if k == start || !b[start].is_ascii_alphabetic() {
        return None;
    }
    let name = html[start..k].to_ascii_lowercase();

    let mut attrs = vec![];
    loop {
        while k < b.len() && (b[k].is_ascii_whitespace() || b[k] == b'/') {
            k += 1;
        }
        match b.get(k)? {
            b'>' => break,
            _ => {}
        }

        let n0 = k;
        while k < b.len() && !b[k].is_ascii_whitespace() && !matches!(b[k], b'=' | b'>' | b'/') {
            k += 1;
        }
        if k == n0 {
            k += 1;
            continue;
        }
        let attr = html[n0..k].to_ascii_lowercase();

        while k < b.len() && b[k].is_ascii_whitespace() {
            k += 1;
        }
        if b.get(k) != Some(&b'=') {
            attrs.push((attr, None));
            continue;
        }
        k += 1;
        while k < b.len() && b[k].is_ascii_whitespace() {
            k += 1;
        }

        let value = match b.get(k)? {
            q @ (b'"' | b'\'') => {
                let end = html[k + 1..].find(*q as char)? + k + 1;
                let v = &html[k + 1..end];
                k = end + 1;
                v
            }
            _ => {
                let v0 = k;
                while k < b.len() && !b[k].is_ascii_whitespace() && b[k] != b'>' {
                    k += 1;
                }
                &html[v0..k]
            }
        };
        attrs.push((attr, Some(unescape(value))));
    }

    let end = k + 1;
    Some((Tag { raw: &html[at..end], name, closing, attrs, dirty: false }, end))
}

/// First case-insensitive match of the ASCII `needle` in `hay`.
fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    h.windows(n.len()).position(|w| w.eq_ignore_ascii_case(n))
}

/// Cuts `html` into tokens; `None` when there are more than `max` of them or
/// `deadline` passes (hostile markup can make tag parsing quadratic).
pub fn scan(html: &str, max: usize, deadline: Instant) -> Option<Vec<Tok<'_>>> {
    let mut out = vec![];
    let mut at = 0;

    while at < html.len() {
        if out.len() > max || Instant::now() > deadline {
            return None;
        }

        let Some(lt) = html[at..].find('<').map(|i| i + at) else {
            out.push(Tok::Text(&html[at..]));
            break;
        };
        if lt > at {
            out.push(Tok::Text(&html[at..lt]));
        }

        if html[lt..].starts_with("<!") || html[lt..].starts_with("<?") {
            let end = if html[lt..].starts_with("<!--") { html[lt..].find("-->").map(|i| i + 3) } else { html[lt..].find('>').map(|i| i + 1) };
            let end = end.map_or(html.len(), |e| e + lt);
            out.push(Tok::Raw(&html[lt..end]));
            at = end;
            continue;
        }

        let Some((tag, end)) = parse_tag(html, lt) else {
            // A lone `<`: plain text.
            out.push(Tok::Text(&html[lt..lt + 1]));
            at = lt + 1;
            continue;
        };

        let raw_body = (!tag.closing && matches!(tag.name.as_str(), "style" | "script")).then(|| tag.name.clone());
        out.push(Tok::Tag(tag));
        at = end;

        if let Some(name) = raw_body {
            let close = format!("</{name}");
            let stop = find_ci(&html[at..], &close).map_or(html.len(), |i| i + at);
            out.push(if name == "style" { Tok::Style(&html[at..stop]) } else { Tok::Raw(&html[at..stop]) });
            at = stop;
        }
    }
    Some(out)
}
