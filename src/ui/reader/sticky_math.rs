//! The pure maths of the sticky header: which message's header is pinned to
//! the top of the viewport, and where. No widgets, so it is tested on numbers.

/// One message card in content coordinates (the scrolled area's own, not the viewport's).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub top: f64,
    pub bottom: f64,
    pub open: bool,
}

/// The header to draw on top of the viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinned {
    pub index: usize,
    /// Distance of the pinned header's top from the viewport's top: 0 while it
    /// sticks, negative while the next card's header pushes it out.
    pub offset: f64,
}

/// The pinned header for a viewport that starts at `scroll`. `spans` are in
/// reading order and do not overlap; `head_h` is the height of one header.
///
/// A header is pinned only once its own has scrolled off the top, so it takes
/// over from the real one at the very same place and nothing jumps.
pub fn pinned(spans: &[Span], scroll: f64, head_h: f64) -> Option<Pinned> {
    // The last card that starts above the viewport's top edge.
    let index = spans.partition_point(|s| s.top < scroll).checked_sub(1)?;
    let s = spans[index];

    // A folded card has no body to scroll under its header; one that ended is not under the viewport.
    if !s.open || s.bottom <= scroll || s.bottom - s.top <= head_h {
        return None;
    }

    Some(Pinned { index, offset: (s.bottom - scroll - head_h).min(0.0) })
}

/// Where to scroll so the latest message's header (at `top`, `head_h` tall) is
/// readable with the start of its body, or `None` when it already is. `lead` is
/// the space kept above it, `body` how much of the body should be visible.
pub fn reveal(top: f64, head_h: f64, scroll: f64, page: f64, lead: f64, body: f64) -> Option<f64> {
    let seen = top >= scroll && top + head_h + body <= scroll + page;
    (!seen).then(|| (top - lead).max(0.0))
}

#[cfg(test)]
#[path = "sticky_math_tests.rs"]
mod tests;
