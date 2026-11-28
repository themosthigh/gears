//! A tolerant tag scanner for sanitised HTML: a flat arena of elements and
//! text runs with their byte ranges, enough to find and wrap quoted text.
//! It never builds output from the scanned text, so it cannot be used to
//! smuggle markup; the sanitiser stays the only security layer.

pub const ROOT: usize = 0;

const VOID: [&str; 9] = ["br", "hr", "img", "wbr", "col", "area", "input", "meta", "link"];

pub struct Node {
    /// Lowercase tag name; `None` for a text run.
    pub name: Option<String>,
    pub attrs: Vec<(String, String)>,
    /// Byte range of the whole node, tags included.
    pub start: usize,
    pub end: usize,
    /// Where the closing tag begins (the end of the content).
    pub inner_end: usize,
    pub parent: usize,
    pub children: Vec<usize>,
}

pub struct Doc<'a> {
    pub src: &'a str,
    /// Document order; index 0 is a virtual root around everything.
    pub nodes: Vec<Node>,
}

fn node(name: Option<String>, attrs: Vec<(String, String)>, start: usize, end: usize, parent: usize) -> Node {
    Node { name, attrs, start, end, inner_end: end, parent, children: vec![] }
}

/// Reads `name`, attributes and the closing `>` of the tag at `at` (just
/// after `<`). Returns the name, attributes, byte after `>` and whether it self-closed.
fn read_tag(src: &str, at: usize) -> Option<(String, Vec<(String, String)>, usize, bool)> {
    let b = src.as_bytes();
    let mut i = at;
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-') {
        i += 1;
    }
    let name = src[at..i].to_ascii_lowercase();
    let mut attrs = vec![];
    let mut closed = false;

    loop {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            closed = b[i] == b'/';
            i += 1;
        }
        if i >= b.len() {
            return None;
        }
        if b[i] == b'>' {
            return Some((name, attrs, i + 1, closed));
        }

        let from = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && !matches!(b[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let key = src[from..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }

        let mut value = String::new();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let q = b[i];
                let s = i + 1;
                i = s + b[s.min(b.len())..].iter().position(|c| *c == q)?;
                value = src[s..i].to_string();
                i += 1;
            } else {
                let s = i;
                while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'>' {
                    i += 1;
                }
                value = src[s..i].to_string();
            }
        }
        if !key.is_empty() {
            attrs.push((key, value));
        } else if i == from {
            i += 1; // NOTE: always advances, so hostile input cannot loop.
        }
    }
}

impl<'a> Doc<'a> {
    pub fn parse(src: &'a str) -> Self {
        let mut nodes = vec![node(Some(String::new()), vec![], 0, src.len(), ROOT)];
        let mut stack = vec![ROOT];
        let (b, mut i, mut text_from) = (src.as_bytes(), 0, 0);

        while i < b.len() {
            if b[i] != b'<' {
                i += 1;
                continue;
            }
            let rest = &src[i..];
            let flush = |nodes: &mut Vec<Node>, stack: &[usize], to: usize, text_from: usize| {
                if text_from < to {
                    let p = *stack.last().unwrap_or(&ROOT);
                    nodes.push(node(None, vec![], text_from, to, p));
                    let id = nodes.len() - 1;
                    nodes[p].children.push(id);
                }
            };

            if rest.starts_with("<!--") {
                flush(&mut nodes, &stack, i, text_from);
                i = rest.find("-->").map_or(src.len(), |k| i + k + 3);
                text_from = i;
            } else if rest.starts_with("</") {
                let Some((name, _, next, _)) = read_tag(src, i + 2) else { break };
                flush(&mut nodes, &stack, i, text_from);
                if let Some(pos) = stack.iter().rposition(|&n| nodes[n].name.as_deref() == Some(&name)).filter(|p| *p > 0) {
                    for &n in stack[pos..].iter().rev() {
                        nodes[n].inner_end = i;
                        nodes[n].end = if nodes[n].name.as_deref() == Some(&name) { next } else { i };
                    }
                    stack.truncate(pos);
                }
                i = next;
                text_from = i;
            } else if rest[1..].starts_with(|c: char| c.is_ascii_alphabetic()) {
                let Some((name, attrs, next, selfclosed)) = read_tag(src, i + 1) else { break };
                flush(&mut nodes, &stack, i, text_from);
                let p = *stack.last().unwrap_or(&ROOT);
                let void = selfclosed || VOID.contains(&name.as_str());
                nodes.push(node(Some(name), attrs, i, if void { next } else { src.len() }, p));
                let id = nodes.len() - 1;
                nodes[p].children.push(id);
                if !void {
                    stack.push(id);
                }
                i = next;
                text_from = i;
            } else {
                i += 1;
            }
        }

        if text_from < src.len() {
            let p = *stack.last().unwrap_or(&ROOT);
            nodes.push(node(None, vec![], text_from, src.len(), p));
            let id = nodes.len() - 1;
            nodes[p].children.push(id);
        }
        Self { src, nodes }
    }

    pub fn is_element(&self, id: usize) -> bool {
        id != ROOT && self.nodes[id].name.is_some()
    }

    pub fn name(&self, id: usize) -> &str {
        self.nodes[id].name.as_deref().unwrap_or("")
    }

    pub fn attr(&self, id: usize, key: &str) -> Option<&str> {
        self.nodes[id].attrs.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// The first `limit` characters of the visible text under `id`, whitespace squashed.
    pub fn lead(&self, id: usize, limit: usize) -> String {
        let mut out = String::new();
        self.collect_text(id, &mut out, limit);
        super::marks::squash(&out).chars().take(limit).collect()
    }

    fn collect_text(&self, id: usize, out: &mut String, limit: usize) {
        let n = &self.nodes[id];
        if out.chars().count() > limit + 8 {
            return;
        }
        match n.name.as_deref() {
            None => out.push_str(&super::marks::decode(&self.src[n.start..n.end])),
            Some("br") => out.push(' '),
            Some(_) => n.children.iter().for_each(|&c| self.collect_text(c, out, limit)),
        }
    }

    /// Whether `id` shows anything: text, or an image.
    pub fn is_visible(&self, id: usize) -> bool {
        let n = &self.nodes[id];
        match n.name.as_deref() {
            None => !super::marks::squash(&super::marks::decode(&self.src[n.start..n.end])).is_empty(),
            Some("img") => true,
            Some(_) => n.children.iter().any(|&c| self.is_visible(c)),
        }
    }
}
