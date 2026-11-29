//! Reads composer HTML into a `Doc`. Only what `html_out` lets through is
//! understood (formatting, lists, quotes, links, a few style declarations);
//! everything else is flattened to plain text, never executed or fetched.

use super::command::Align;
use super::css;
use super::html_out::is_safe_link;
use super::rich::{Block, Doc, INDENT_PX, Layout, List, MAX_INDENT, MAX_QUOTE, Style};
use super::rich_css::{align_of, px_of, size_of};
use super::rich_tokens::{Tok, tokens};

/// Elements that have no closing tag.
const VOID: [&str; 3] = ["br", "hr", "img"];

/// What an element changes; restored when it closes.
#[derive(Clone)]
struct Scope {
    style: Style,
    layout: Layout,
    align: Option<Align>,
    list: List,
    depth: u8,
}

struct Frame {
    name: String,
    before: Scope,
    /// Paragraphs finished when the element opened; none since means it is empty.
    emitted: usize,
}

struct Parser {
    blocks: Vec<Block>,
    cur: Block,
    now: Scope,
    frames: Vec<Frame>,
    /// A `<br>` was the last thing seen in this paragraph.
    after_br: bool,
}

pub fn parse(html: &str) -> Doc {
    let mut p = Parser {
        blocks: vec![],
        cur: Block::default(),
        now: Scope { style: Style::default(), layout: Layout::default(), align: None, list: List::None, depth: 0 },
        frames: vec![],
        after_br: false,
    };

    for tok in tokens(html) {
        match tok {
            Tok::Text(t) => p.text(&t),
            Tok::Open { name, attrs } => p.open(&name, &attrs),
            Tok::Close(name) => p.close(&name),
        }
    }

    if !p.cur.runs.is_empty() {
        p.emit();
    }
    if p.blocks.is_empty() {
        p.blocks.push(Block::default());
    }
    Doc { blocks: p.blocks }
}

impl Parser {
    fn emit(&mut self) {
        if let Some(last) = self.cur.runs.last_mut() {
            last.text.truncate(last.text.trim_end().len());
        }
        self.cur.runs.retain(|r| !r.text.is_empty());
        let fresh = Block::with(self.now.layout, self.now.align);
        self.blocks.push(std::mem::replace(&mut self.cur, fresh));
        self.after_br = false;
    }

    /// Text with runs of whitespace folded to one space, as a browser would.
    fn text(&mut self, raw: &str) {
        let mut t = String::with_capacity(raw.len());
        for c in raw.chars() {
            if !c.is_whitespace() || !t.ends_with(' ') {
                t.push(if c.is_whitespace() { ' ' } else { c });
            }
        }
        let t = if self.cur.runs.is_empty() { t.trim_start() } else { &t };
        if !t.is_empty() {
            self.cur.push(t, &self.now.style);
            self.after_br = false;
        }
    }

    fn open(&mut self, name: &str, attrs: &[(String, String)]) {
        if name == "br" {
            if !self.cur.runs.is_empty() || self.after_br {
                self.emit();
            }
            self.after_br = true;
            return;
        }
        if VOID.contains(&name) {
            return;
        }

        let before = self.now.clone();
        let block = matches!(name, "p" | "div" | "li" | "blockquote" | "ul" | "ol");
        if block && !self.cur.runs.is_empty() {
            self.emit();
        }

        let attr = |k: &str| attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        match name {
            "b" | "strong" => self.now.style.bold = true,
            "i" | "em" => self.now.style.italic = true,
            "u" => self.now.style.underline = true,
            "s" | "strike" => self.now.style.strike = true,
            "a" => self.now.style.link = attr("href").filter(|u| is_safe_link(u)).map(|u| u.trim().to_string()),
            "font" => self.font(attr("color"), attr("face"), attr("size")),
            "blockquote" => self.now.layout.quote = (self.now.layout.quote + 1).min(MAX_QUOTE),
            "ul" | "ol" => {
                if self.now.depth > 0 {
                    self.now.layout.indent = (self.now.layout.indent + 1).min(MAX_INDENT);
                }
                self.now.depth += 1;
                self.now.list = if name == "ol" { List::Number } else { List::Bullet };
            }
            "li" => self.now.layout.list = if self.now.list == List::None { List::Bullet } else { self.now.list },
            _ => {}
        }
        if let Some(style) = attr("style") {
            self.style_attr(style, block);
        }

        if block {
            self.cur = Block::with(self.now.layout, self.now.align);
            self.after_br = false;
        }
        self.frames.push(Frame { name: name.to_string(), before, emitted: self.blocks.len() });
    }

    fn close(&mut self, name: &str) {
        let Some(at) = self.frames.iter().rposition(|f| f.name == name) else { return };

        // Anything left open inside it ends with it.
        while self.frames.len() > at + 1 {
            let inner = self.frames.pop().map(|f| f.before);
            self.now = inner.unwrap_or_else(|| self.now.clone());
        }
        let Some(frame) = self.frames.pop() else { return };

        // NOTE: an empty paragraph, item or division is still a line the person sees.
        let empty_line = matches!(name, "p" | "div" | "li") && self.blocks.len() == frame.emitted;
        let block = matches!(name, "p" | "div" | "li" | "blockquote" | "ul" | "ol");
        if block && (!self.cur.runs.is_empty() || empty_line) {
            self.emit();
        }
        self.now = frame.before;
        if self.cur.runs.is_empty() {
            self.cur = Block::with(self.now.layout, self.now.align);
        }
    }

    fn font(&mut self, color: Option<&str>, face: Option<&str>, size: Option<&str>) {
        let s = &mut self.now.style;
        s.fg = color.filter(|c| css::is_color(c)).map(|c| c.trim().to_string()).or(s.fg.take());
        s.font = face.filter(|f| css::is_font_family(f, false)).map(|f| f.trim().to_string()).or(s.font.take());
        s.size = size.and_then(|n| n.trim().parse().ok()).filter(|n| (1..=7).contains(n)).or(s.size);
    }

    fn style_attr(&mut self, style: &str, block: bool) {
        for (prop, value) in style.split(';').filter_map(|d| d.split_once(':')) {
            let (prop, value) = (prop.trim().to_ascii_lowercase(), value.trim());
            let s = &mut self.now.style;
            match prop.as_str() {
                "color" if css::is_color(value) => s.fg = Some(value.to_string()),
                "background-color" if css::is_color(value) => s.bg = Some(value.to_string()),
                "font-family" if css::is_font_family(value, true) => s.font = Some(value.to_string()),
                "font-size" => s.size = size_of(value).or(s.size),
                "text-align" if block => self.now.align = align_of(value),
                "margin-left" if block => {
                    let steps = px_of(value).map_or(0, |px| (px / INDENT_PX as f64).round() as u8);
                    self.now.layout.indent = (self.now.layout.indent + steps).min(MAX_INDENT);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
#[path = "rich_parse_tests.rs"]
mod tests;
