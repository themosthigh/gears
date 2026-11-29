//! The colour-adaptation transform. A single pass over the sanitiser's
//! output keeps a stack of the effective background and text colour of every
//! open element, recolours each element against it (`paint`), and writes the
//! rest back untouched. Runs after sanitising and before the page is built.
//!
//! Properties the tests hold it to: idempotent, never drops or reorders
//! markup or text, never panics, and gives up (`None`) past its budget.

use std::time::{Duration, Instant};

use super::css;
use super::paint::{self, Frame, Input, Pal};
use super::scan::{self, Tag, Tok};
use super::chip;

/// How much hostile or huge input the transform will chew on.
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub bytes: usize,
    pub tokens: usize,
    pub depth: usize,
    pub time: Duration,
}

impl Budget {
    pub const DEFAULT: Budget = Budget { bytes: 400_000, tokens: 40_000, depth: 256, time: Duration::from_millis(250) };
}

/// Recolours `html` for the dark page described by `pal`; `None` when the
/// budget is exceeded, in which case the caller shows the original on white.
pub fn adapt(html: &str, pal: &mut Pal, budget: Budget) -> Option<String> {
    if html.len() > budget.bytes {
        return None;
    }
    let deadline = Instant::now() + budget.time;
    let toks = scan::scan(html, budget.tokens, deadline)?;

    let mut out = String::with_capacity(html.len() + html.len() / 8);
    let mut stack: Vec<(String, Frame)> = vec![];
    let root = pal.root();

    for (n, tok) in toks.into_iter().enumerate() {
        if n % 128 == 0 && Instant::now() > deadline {
            return None;
        }

        match tok {
            Tok::Text(t) | Tok::Raw(t) => out.push_str(t),
            Tok::Style(sheet) => {
                let frame = stack.last().map_or(root, |s| s.1);
                out.push_str(&css::map_blocks(sheet, |list| {
                    paint::paint(&Input { name: "", bgcolor: None, color: None }, list, &frame, pal);
                }));
            }
            Tok::Tag(tag) if tag.closing => {
                // NOTE: closes the nearest open element of that name; a stray end tag changes nothing.
                if let Some(at) = stack.iter().rposition(|(n, _)| *n == tag.name) {
                    stack.truncate(at);
                }
                tag.write(&mut out);
            }
            Tok::Tag(mut tag) => {
                let parent = stack.last().map_or(root, |s| s.1);
                let frame = recolour(&mut tag, &parent, pal);
                tag.write(&mut out);

                if !tag.is_void() {
                    if stack.len() >= budget.depth {
                        return None;
                    }
                    stack.push((tag.name, frame));
                }
            }
        }
    }
    Some(out)
}

/// Recolours one open tag in place; returns the frame for its children.
fn recolour(tag: &mut Tag, parent: &Frame, pal: &mut Pal) -> Frame {
    // NOTE: the chip's own light background is ours; repainting it would undo it (and break idempotency).
    if tag.attr(chip::MARK).is_some() {
        return *parent;
    }

    let list_src = tag.attr("style").map(str::to_string);
    let mut list = list_src.as_deref().map(css::decls).unwrap_or_default();
    let before = list.clone();

    let input = Input { name: &tag.name, bgcolor: tag.attr("bgcolor"), color: tag.attr("color") };
    let (frame, out) = paint::paint(&input, &mut list, parent, pal);

    if list != before {
        tag.set("style", css::join(&list));
    }
    if let Some(v) = out.bgcolor {
        tag.set("bgcolor", v);
    }
    if let Some(v) = out.color {
        tag.set("color", v);
    }

    // Logos drawn for white only need help when the author put them on white (or nothing).
    if !parent.dark_orig && chip::wants_chip(tag) {
        chip::apply(tag);
    }
    frame
}

#[cfg(test)]
#[path = "adapt_tests.rs"]
mod tests;
