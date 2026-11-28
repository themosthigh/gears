//! Splits a plain-text body into the author's words and the quoted text
//! (`>` lines, "On ... wrote:" attributions, forwarded headers), and decides
//! what to fold behind the "•••" chip. Pure, so it is tested without a display.

use super::marks;

#[derive(Debug, PartialEq)]
pub enum Seg {
    Text(String),
    /// Quoted text shown as is: it is interleaved with answers.
    Quote(String),
    /// Quoted text behind the chip.
    Folded(String),
}

#[derive(PartialEq)]
enum Kind {
    Text,
    /// `>` lines, with the attribution that introduces them.
    Quote,
    /// A forwarded or original-message header and everything after it.
    Tail,
}

fn is_quote_line(l: &str) -> bool {
    l.trim_start().starts_with('>')
}

/// The quote lines without their `>` markers (nesting depth is not kept).
fn unquote(lines: &[&str]) -> String {
    let rows: Vec<&str> = lines.iter().map(|l| l.trim_start().trim_start_matches(['>', ' ']).trim_end()).collect();
    rows.join("\n").trim_matches('\n').to_string()
}

/// Line ranges with their kind, in order.
fn runs(lines: &[&str]) -> Vec<(Kind, usize, usize)> {
    let mut out: Vec<(Kind, usize, usize)> = vec![];
    let (mut cursor, mut i) = (0, 0);

    while i < lines.len() {
        let tail = marks::is_forward_marker(lines[i]);
        if !tail && !is_quote_line(lines[i]) {
            i += 1;
            continue;
        }

        let mut start = i;
        let end = if tail {
            lines.len()
        } else {
            let mut j = i;
            // A blank line inside a quote stays in it when more quote follows.
            while j < lines.len() && (is_quote_line(lines[j]) || (lines[j].trim().is_empty() && lines.get(j + 1).is_some_and(|l| is_quote_line(l)))) {
                j += 1;
            }
            j
        };

        // The attribution sits right above, maybe wrapped over two lines.
        if !tail {
            let mut k = start;
            if k > cursor && lines[k - 1].trim().is_empty() {
                k -= 1;
            }
            if k > cursor && marks::is_attribution(lines[k - 1]) {
                start = k - 1;
            } else if k > cursor + 1 && marks::is_attribution(&format!("{} {}", lines[k - 2], lines[k - 1])) {
                start = k - 2;
            }
        }

        if start > cursor {
            out.push((Kind::Text, cursor, start));
        }
        out.push((if tail { Kind::Tail } else { Kind::Quote }, start, end));
        cursor = end;
        i = end;
    }

    if cursor < lines.len() {
        out.push((Kind::Text, cursor, lines.len()));
    }
    out
}

/// The body as text and quote segments. Quotes fold unless the message has
/// no words of its own, or its quotes are interleaved with answers.
pub fn segments(body: &str) -> Vec<Seg> {
    let lines: Vec<&str> = body.lines().collect();
    let runs = runs(&lines);
    let has_words = |r: &(Kind, usize, usize)| r.0 == Kind::Text && lines[r.1..r.2].iter().any(|l| !l.trim().is_empty());

    let quotes: Vec<usize> = (0..runs.len()).filter(|&i| runs[i].0 != Kind::Text).collect();
    let own = runs.iter().any(has_words);
    let inline = quotes.len() > 1 && (quotes[0]..quotes[quotes.len() - 1]).any(|i| has_words(&runs[i]));
    let fold = own && !inline;

    runs.iter()
        .filter(|r| lines[r.1..r.2].iter().any(|l| !l.trim().is_empty()))
        .map(|r| {
            let part = &lines[r.1..r.2];
            match (&r.0, fold) {
                (Kind::Text, _) => Seg::Text(part.join("\n").trim_matches('\n').trim_end().to_string()),
                (Kind::Quote, true) => Seg::Folded(unquote(part)),
                (Kind::Quote, false) => Seg::Quote(unquote(part)),
                (Kind::Tail, true) => Seg::Folded(part.join("\n").trim().to_string()),
                (Kind::Tail, false) => Seg::Text(part.join("\n").trim().to_string()),
            }
        })
        .collect()
}
