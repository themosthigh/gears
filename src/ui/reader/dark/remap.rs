//! The colour policy: where a colour moves for a dark page. Lightness moves
//! in OKLCH, so hue and (as far as the gamut allows) chroma survive; every
//! result is checked against its background with the WCAG ratio.

use super::color::Rgb;
use super::oklab::{Lch, contrast, from_lch, to_lch};

/// WCAG AA for text, and for borders that carry meaning.
pub const MIN_TEXT: f64 = 4.5;
pub const MIN_BORDER: f64 = 3.0;
/// Results aim a little above the floor so 8-bit rounding never drops below it.
const MARGIN: f64 = 0.1;

/// At or above this OKLCH lightness a background counts as "light" and is
/// darkened; below it the author already made a dark one, which stays.
// NOTE: this is what keeps already-dark mail from being inverted twice.
const LIGHT_FROM: f64 = 0.5;

pub fn is_light(c: Rgb) -> bool {
    to_lch(c).l >= LIGHT_FROM
}

/// A light background as a dark surface: the lighter it was, the closer to
/// the canvas it lands (white becomes the canvas, a light tint a faint panel).
/// `fg` is the page's default text, which must stay readable on the result.
pub fn surface(c: Rgb, fg: Rgb) -> Rgb {
    let lch = to_lch(c);
    let mut out = if lch.l >= LIGHT_FROM {
        from_lch(Lch { l: 0.22 + (1.0 - lch.l) * 0.30, c: lch.c * 0.75, h: lch.h })
    } else {
        c
    };

    // Saturated colours can be bright at a low OKLCH lightness; darken until the default text reads.
    let mut l = to_lch(out);
    while contrast(out, fg) < MIN_TEXT + MARGIN && l.l > 0.02 {
        l.l -= 0.01;
        out = from_lch(l);
    }
    out
}

/// `c` moved to at least `floor` against `bg`, unchanged when it already is.
/// Dark text on a dark background is mirrored in lightness first, so a near
/// black becomes a near white instead of the faintest grey that passes.
pub fn lift(c: Rgb, bg: Rgb, floor: f64) -> Rgb {
    if contrast(c, bg) >= floor {
        return c;
    }

    let lch = to_lch(c);
    let (white, black) = (Rgb::new(255, 255, 255), Rgb::new(0, 0, 0));
    let up = contrast(white, bg) >= contrast(black, bg);
    let (mut l, step) = if up { (lch.l.max(1.0 - lch.l), 0.005) } else { (lch.l.min(1.0 - lch.l), -0.005) };

    while (0.0..=1.0).contains(&l) {
        let out = from_lch(Lch { l, ..lch });
        if contrast(out, bg) >= floor + MARGIN {
            return out;
        }
        l += step;
    }
    if up { white } else { black }
}

pub fn text_on(c: Rgb, bg: Rgb) -> Rgb {
    lift(c, bg, MIN_TEXT)
}

/// A divider that is only decoration: light ones become dark surfaces too.
pub fn soft_border(c: Rgb, fg: Rgb) -> Rgb {
    surface(c, fg)
}

/// A rule that means something (a quote bar): kept as it is when it shows,
/// lifted to 3:1 when it does not.
pub fn strong_border(c: Rgb, bg: Rgb) -> Rgb {
    lift(c, bg, MIN_BORDER)
}

#[cfg(test)]
#[path = "remap_tests.rs"]
mod tests;
