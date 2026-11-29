//! Reads the few CSS values composer HTML can carry (alignment, lengths and
//! font sizes) into the editor's own terms.

use super::command::Align;
use super::rich::nearest_size;

pub fn align_of(v: &str) -> Option<Align> {
    match v.to_ascii_lowercase().as_str() {
        "left" | "start" => Some(Align::Left),
        "center" => Some(Align::Center),
        "right" | "end" => Some(Align::Right),
        "justify" => Some(Align::Justify),
        _ => None,
    }
}

/// A CSS length in pixels, for the units the sanitizer allows.
pub fn px_of(v: &str) -> Option<f64> {
    let v = v.trim().to_ascii_lowercase();
    let digits = v.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
    let n: f64 = digits.parse().ok()?;
    match &v[digits.len()..] {
        "" | "px" => Some(n),
        "pt" => Some(n * 4.0 / 3.0),
        "em" | "rem" => Some(n * 16.0),
        "%" => Some(n * 0.16),
        _ => None,
    }
}

pub fn size_of(v: &str) -> Option<u8> {
    let keyword = ["xx-small", "x-small", "small", "medium", "large", "x-large", "xx-large", "xxx-large"];
    match keyword.iter().position(|k| *k == v.to_ascii_lowercase()) {
        // NOTE: `xx-small` has no step of its own below the legacy scale.
        Some(i) => Some((i as u8).max(1)),
        None => px_of(v).map(nearest_size),
    }
}
