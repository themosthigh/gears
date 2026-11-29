//! Small logos drawn for a white page (dark marks on transparent PNG or SVG)
//! vanish on a dark one. They get a subtle light chip behind them. Photos
//! and big images are never touched, and nothing is ever inverted.

use super::scan::Tag;
use crate::ui::reader::sanitize::decode_remote;

/// Marks an image that already has its chip, so a second pass leaves it be.
pub const MARK: &str = "data-gears-chip";
const CHIP: &str = "background-color:#f2f2f2;border-radius:4px;padding:2px 4px";

/// Words in the alt text of a logo.
const LOGO_WORDS: [&str; 4] = ["logo", "brand", "wordmark", "icon"];

/// Pixel value of a `width="120"` style attribute; `None` for `50%`, `auto`, junk.
fn pixels(v: Option<&str>) -> Option<u32> {
    v?.trim().trim_end_matches("px").parse().ok()
}

/// The image's file type from its URL, when it says: `png`, `svg`, `jpg`...
fn format_of(src: &str) -> Option<String> {
    let lower = src.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("data:image/") {
        return rest.split([';', ',', '+']).next().map(str::to_string);
    }

    let url = src.strip_prefix("gears-img:///").and_then(|p| decode_remote(p)).unwrap_or_else(|| src.to_string());
    let path = url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    path.rsplit_once('.').map(|(_, ext)| ext.to_string()).filter(|e| e.len() <= 4)
}

/// Whether `tag` is a small logo-like image that is worth a chip.
// NOTE: the pixels are never looked at; size, file type and alt text are the whole heuristic.
pub fn wants_chip(tag: &Tag) -> bool {
    if tag.name != "img" || tag.closing || tag.attr(MARK).is_some() {
        return false;
    }

    let (w, h) = (pixels(tag.attr("width")), pixels(tag.attr("height")));
    if w.is_none_or(|w| w > 240) || h.is_some_and(|h| h > 120) {
        return false;
    }

    let format = tag.attr("src").and_then(format_of);
    // Photos and animations: never.
    if format.as_deref().is_some_and(|f| ["jpg", "jpeg", "gif"].contains(&f)) {
        return false;
    }

    let alt = tag.attr("alt").unwrap_or("").to_ascii_lowercase();
    let named = LOGO_WORDS.iter().any(|w| alt.contains(w));
    let transparent_kind = format.as_deref().is_some_and(|f| ["png", "svg"].contains(&f));
    named || (transparent_kind && !alt.trim().is_empty() && w.is_some_and(|w| w <= 200) && h.is_some_and(|h| h <= 80))
}

/// Adds the chip to the tag's style and marks it.
pub fn apply(tag: &mut Tag) {
    let style = match tag.attr("style").map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => format!("{};{CHIP}", s.trim_end_matches(';')),
        None => CHIP.to_string(),
    };
    tag.set("style", style);
    tag.set(MARK, "1".into());
}
