//! A small, strict CSS colour parser: hex (3/4/6/8 digits), `rgb()`/`rgba()`,
//! `hsl()`/`hsla()` (comma or space syntax) and the named colours. Anything
//! else (`currentcolor`, `var()`, `inherit`, junk) is `None`, so callers leave
//! the author's text untouched.

use super::names::named;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// A parsed colour with its alpha (0.0 transparent to 1.0 opaque).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parsed {
    pub rgb: Rgb,
    pub alpha: f64,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// `#rrggbb`.
    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// `self` at `alpha` painted over `under`.
    pub fn over(self, alpha: f64, under: Rgb) -> Rgb {
        let mix = |t: u8, b: u8| (f64::from(t) * alpha + f64::from(b) * (1.0 - alpha)).round().clamp(0.0, 255.0) as u8;
        Rgb::new(mix(self.r, under.r), mix(self.g, under.g), mix(self.b, under.b))
    }
}

/// Parses one CSS colour value. `legacy` also accepts the bare `ffffff`
/// that old `bgcolor="..."` attributes carry.
pub fn parse(input: &str, legacy: bool) -> Option<Parsed> {
    let s = input.trim().to_ascii_lowercase();
    // WARN: huge junk values are rejected early; this runs on hostile input.
    if s.is_empty() || s.len() > 80 {
        return None;
    }

    let opaque = |v: u32| Parsed { rgb: Rgb::new((v >> 16) as u8, (v >> 8) as u8, v as u8), alpha: 1.0 };
    if s == "transparent" {
        return Some(Parsed { rgb: Rgb::new(0, 0, 0), alpha: 0.0 });
    }
    if let Some(h) = s.strip_prefix('#') {
        return hex(h);
    }
    if let Some(args) = func(&s, &["rgba", "rgb"]) {
        return rgb_args(&args);
    }
    if let Some(args) = func(&s, &["hsla", "hsl"]) {
        return hsl_args(&args);
    }
    if let Some(v) = named(&s) {
        return Some(opaque(v));
    }
    if legacy && matches!(s.len(), 3 | 6) { hex(&s) } else { None }
}

fn hex(h: &str) -> Option<Parsed> {
    if !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let digits: Vec<u32> = h.chars().filter_map(|c| c.to_digit(16)).collect();
    let pair = |i: usize| digits[i] * 16 + digits[i + 1];
    let (r, g, b, a) = match digits.len() {
        3 | 4 => (digits[0] * 17, digits[1] * 17, digits[2] * 17, digits.get(3).map_or(255, |d| d * 17)),
        6 | 8 => (pair(0), pair(2), pair(4), if digits.len() == 8 { pair(6) } else { 255 }),
        _ => return None,
    };
    Some(Parsed { rgb: Rgb::new(r as u8, g as u8, b as u8), alpha: f64::from(a) / 255.0 })
}

/// The numbers inside `name( ... )`, split on commas, spaces and `/`.
fn func(s: &str, names: &[&str]) -> Option<Vec<String>> {
    let inner = names.iter().find_map(|n| s.strip_prefix(n)?.trim_start().strip_prefix('('))?.strip_suffix(')')?;
    let parts: Vec<String> = inner.split([',', ' ', '/']).filter(|p| !p.is_empty()).map(str::to_string).collect();
    (3..=4).contains(&parts.len()).then_some(parts)
}

/// A number, or a percentage mapped onto `scale`.
fn number(s: &str, scale: f64) -> Option<f64> {
    let v = match s.strip_suffix('%') {
        Some(p) => p.parse::<f64>().ok()? / 100.0 * scale,
        None => s.parse::<f64>().ok()?,
    };
    v.is_finite().then_some(v)
}

fn alpha_of(args: &[String]) -> Option<f64> {
    args.get(3).map_or(Some(1.0), |a| number(a, 1.0)).map(|a| a.clamp(0.0, 1.0))
}

fn rgb_args(a: &[String]) -> Option<Parsed> {
    let ch = |i: usize| number(&a[i], 255.0).map(|v| v.round().clamp(0.0, 255.0) as u8);
    Some(Parsed { rgb: Rgb::new(ch(0)?, ch(1)?, ch(2)?), alpha: alpha_of(a)? })
}

fn hsl_args(a: &[String]) -> Option<Parsed> {
    let h = a[0].trim_end_matches("deg").parse::<f64>().ok()?.rem_euclid(360.0) / 360.0;
    let (s, l) = (number(&a[1], 1.0)?.clamp(0.0, 1.0), number(&a[2], 1.0)?.clamp(0.0, 1.0));
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let ch = |t: f64| {
        let t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 { p + (q - p) * 6.0 * t } else if t < 0.5 { q } else if t < 2.0 / 3.0 { p + (q - p) * (2.0 / 3.0 - t) * 6.0 } else { p };
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    Some(Parsed { rgb: Rgb::new(ch(h + 1.0 / 3.0), ch(h), ch(h - 1.0 / 3.0)), alpha: alpha_of(a)? })
}

#[cfg(test)]
#[path = "color_tests.rs"]
mod tests;
