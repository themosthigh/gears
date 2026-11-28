//! Folds quoted replies of sanitised HTML behind a "•••" chip, like Gmail.
//! Pure string work: it finds the quote, then wraps it in a native
//! `<details>`, so the chip needs no script and the page's policy stays shut.

use std::ops::Range;

use super::marks;
use super::scan::{Doc, ROOT};

/// The chip. Added after sanitising, never from message content.
const OPEN: &str = "<details class=\"gears-fold\"><summary title=\"Show trimmed content\" aria-label=\"Show trimmed content\">\u{2022}\u{2022}\u{2022}</summary>";
const CLOSE: &str = "</details>";

/// Parents that cannot hold a `<details>`; the parser would throw it out.
const NO_WRAP: [&str; 9] = ["table", "tbody", "thead", "tfoot", "tr", "ul", "ol", "dl", "colgroup"];

enum Cut {
    /// Just this element.
    Node,
    /// This node and everything after it in its parent.
    ToEnd,
}

/// How far a message starts its quote at `id`, if it does.
fn cut(doc: &Doc, id: usize) -> Option<Cut> {
    if !doc.is_element(id) {
        let lead = doc.lead(id, 80);
        return marks::is_forward_marker(&lead).then_some(Cut::ToEnd);
    }

    let name = doc.name(id);
    if name == "blockquote" || (matches!(name, "div" | "section") && doc.attr(id, "class").is_some_and(marks::is_quote_class)) {
        return Some(Cut::Node);
    }
    if doc.attr(id, "id").is_some_and(marks::keep_id) {
        return Some(Cut::ToEnd);
    }

    // Outlook (desktop): a rule above the "From:" block of the quoted mail.
    let style = doc.attr(id, "style").unwrap_or("").to_ascii_lowercase();
    if name == "div" && style.contains("border-top") && style.contains("solid") && marks::is_header_start(&doc.lead(id, 12)) {
        return Some(Cut::ToEnd);
    }

    marks::is_forward_marker(&doc.lead(id, 80)).then_some(Cut::ToEnd)
}

/// Pulls the start back over the "On ... wrote:" line (and an Outlook rule)
/// right before the quote, skipping blank space and line breaks.
fn extend_back(doc: &Doc, kids: &[usize], pos: usize, mut start: usize, rule: bool) -> usize {
    for &k in kids[..pos].iter().rev() {
        let n = &doc.nodes[k];
        if !doc.is_visible(k) && doc.name(k) != "hr" {
            start = start.min(n.start);
            continue;
        }
        if rule && doc.name(k) == "hr" {
            return n.start;
        }
        if marks::is_attribution(&doc.lead(k, 300)) {
            return n.start;
        }
        break;
    }
    start
}

fn collect(doc: &Doc, parent: usize, out: &mut Vec<Range<usize>>) {
    let wrap = !NO_WRAP.contains(&doc.name(parent));
    let kids = &doc.nodes[parent].children;

    for (pos, &c) in kids.iter().enumerate() {
        let found = if wrap { cut(doc, c) } else { None };
        let n = &doc.nodes[c];
        match found {
            Some(Cut::Node) => out.push(extend_back(doc, kids, pos, n.start, false)..n.end),
            Some(Cut::ToEnd) => {
                out.push(extend_back(doc, kids, pos, n.start, true)..doc.nodes[parent].inner_end);
                return;
            }
            None if doc.is_element(c) => collect(doc, c, out),
            None => {}
        }
    }
}

/// Byte ranges of the quoted parts that are safe to fold, in order.
///
/// Folded only when the message has words of its own outside the quote, and
/// not when quotes alternate with the author's text (inline replies), which
/// would hide the answers.
pub fn quote_ranges(html: &str) -> Vec<Range<usize>> {
    let doc = Doc::parse(html);
    let mut found = vec![];
    collect(&doc, ROOT, &mut found);

    // A quote with nothing in it is not worth a chip.
    found.retain(|r| {
        (1..doc.nodes.len()).any(|i| {
            let n = &doc.nodes[i];
            n.start >= r.start && n.end <= r.end && n.children.is_empty() && doc.is_visible(i)
        })
    });
    if found.is_empty() {
        return found;
    }

    // Own words: visible text runs that lie outside every quote.
    let own: Vec<usize> = (1..doc.nodes.len())
        .filter(|&i| doc.nodes[i].name.is_none() && doc.is_visible(i))
        .map(|i| doc.nodes[i].start)
        .filter(|s| !found.iter().any(|r| r.contains(s)))
        .collect();

    let (first, last) = (found[0].start, found[found.len() - 1].end);
    let inline = found.len() > 1 && own.iter().any(|s| *s > first && *s < last);
    if own.is_empty() || inline {
        return vec![];
    }
    found
}

/// `html` with each quote folded behind the chip; unchanged when there is none.
pub fn fold(html: &str) -> String {
    let ranges = quote_ranges(html);
    let mut out = String::with_capacity(html.len() + ranges.len() * (OPEN.len() + CLOSE.len()));
    let mut at = 0;

    for r in ranges {
        out.push_str(&html[at..r.start]);
        out.push_str(OPEN);
        out.push_str(&html[r.start..r.end]);
        out.push_str(CLOSE);
        at = r.end;
    }

    out.push_str(&html[at..]);
    out
}
