//! Writes a `Doc` as composer HTML. The output stays inside the outgoing
//! allow-list (`html_out`) by construction; callers still run it through
//! `sanitize_outgoing`, so a bug here can never widen what is sent.

use std::fmt::Write;

use super::command::Align;
use super::rich::{Block, Doc, INDENT_PX, List, Run, SIZE_PX, Style};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    Quote,
    Bullet,
    Number,
}

pub fn escape(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn to_html(doc: &Doc) -> String {
    let mut out = String::new();
    let mut open: Vec<Open> = vec![];

    for b in &doc.blocks {
        let want = containers(b);
        let keep = open.iter().zip(&want).take_while(|(a, b)| a == b).count();

        while open.len() > keep {
            out.push_str(close_tag(open.pop()));
        }
        for c in &want[keep..] {
            out.push_str(match c {
                Open::Quote => "<blockquote>",
                Open::Bullet => "<ul>",
                Open::Number => "<ol>",
            });
            open.push(*c);
        }
        block(&mut out, b);
    }

    while !open.is_empty() {
        out.push_str(close_tag(open.pop()));
    }
    out
}

fn close_tag(c: Option<Open>) -> &'static str {
    match c {
        Some(Open::Quote) => "</blockquote>",
        Some(Open::Bullet) => "</ul>",
        Some(Open::Number) => "</ol>",
        None => "",
    }
}

/// The elements a paragraph sits in, outermost first. A nested list is one
/// more list element per indent step.
fn containers(b: &Block) -> Vec<Open> {
    let mut c = vec![Open::Quote; b.layout.quote as usize];
    let kind = match b.layout.list {
        List::Bullet => Some(Open::Bullet),
        List::Number => Some(Open::Number),
        List::None => None,
    };
    if let Some(k) = kind {
        c.extend(std::iter::repeat_n(k, b.layout.indent as usize + 1));
    }
    c
}

fn block(out: &mut String, b: &Block) {
    let tag = if b.layout.list == List::None { "p" } else { "li" };
    let mut css = vec![];

    match b.align {
        Some(Align::Left) => css.push("text-align: left".to_string()),
        Some(Align::Center) => css.push("text-align: center".to_string()),
        Some(Align::Right) => css.push("text-align: right".to_string()),
        Some(Align::Justify) => css.push("text-align: justify".to_string()),
        None => {}
    }
    // NOTE: a list's depth is its nesting; only plain paragraphs carry a margin.
    if b.layout.list == List::None && b.layout.indent > 0 {
        css.push(format!("margin-left: {}px", b.layout.indent as u32 * INDENT_PX));
    }

    let style = if css.is_empty() { String::new() } else { format!(" style=\"{}\"", css.join("; ")) };
    let _ = write!(out, "<{tag}{style}>");
    if b.runs.is_empty() {
        out.push_str("<br>");
    }
    for r in &b.runs {
        run(out, r);
    }
    let _ = write!(out, "</{tag}>");
}

fn run(out: &mut String, r: &Run) {
    let s = &r.style;
    let mut closers: Vec<&str> = vec![];

    if let Some(url) = &s.link {
        let _ = write!(out, "<a href=\"{}\">", escape(url));
        closers.push("</a>");
    }
    if let Some(css) = span_css(s) {
        let _ = write!(out, "<span style=\"{}\">", escape(&css));
        closers.push("</span>");
    }
    for (on, open, close) in [(s.bold, "<b>", "</b>"), (s.italic, "<i>", "</i>"), (s.underline, "<u>", "</u>"), (s.strike, "<s>", "</s>")] {
        if on {
            out.push_str(open);
            closers.push(close);
        }
    }

    out.push_str(&escape(&r.text));
    for c in closers.iter().rev() {
        out.push_str(c);
    }
}

fn span_css(s: &Style) -> Option<String> {
    let mut css = vec![];
    if let Some(c) = &s.fg {
        css.push(format!("color: {c}"));
    }
    if let Some(c) = &s.bg {
        css.push(format!("background-color: {c}"));
    }
    if let Some(f) = &s.font {
        css.push(format!("font-family: {f}"));
    }
    if let Some(n) = s.size.and_then(|n| SIZE_PX.get((n as usize).wrapping_sub(1))) {
        css.push(format!("font-size: {n}px"));
    }
    (!css.is_empty()).then(|| css.join("; "))
}

#[cfg(test)]
#[path = "rich_html_tests.rs"]
mod tests;
