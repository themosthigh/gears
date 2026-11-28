//! The reader's colour tokens and the contrast maths behind them. The CSS in
//! `style.rs` is built from these constants and `palette_tests` checks every
//! text and component pair against WCAG AA, so a tweak cannot drop below it.

pub type Rgba = (f64, f64, f64, f64);

/// Foreground alpha of secondary text (snippet, date, "to me", chevron).
/// NOTE: not `.dim-label`, whose 0.55 opacity is about 3.3:1 on white.
pub const META_ALPHA: f64 = 0.80;
/// Header hover, pressed and the native "•••" chip, as alpha of the foreground.
pub const HOVER_ALPHA: f64 = 0.08;
pub const PRESSED_ALPHA: f64 = 0.14;
pub const CHIP_ALPHA: f64 = 0.10;
pub const CHIP_HOVER_ALPHA: f64 = 0.18;
/// Hairline between messages. Decorative, so it is exempt from the contrast floor.
pub const DIVIDER_ALPHA: f64 = 0.10;

/// What libadwaita 1.x resolves `@view_bg_color`, `@view_fg_color` and
/// `@accent_color` to. WARN: read with `gui_probe_theme_colours`; recheck on a libadwaita update.
pub struct Theme {
    pub name: &'static str,
    pub bg: Rgba,
    pub fg: Rgba,
    pub accent: Rgba,
}

pub const LIGHT: Theme = Theme { name: "light", bg: (255.0, 255.0, 255.0, 1.0), fg: (0.0, 0.0, 6.0, 0.8), accent: (4.0, 97.0, 190.0, 1.0) };
pub const DARK: Theme = Theme { name: "dark", bg: (29.0, 29.0, 32.0, 1.0), fg: (255.0, 255.0, 255.0, 1.0), accent: (129.0, 208.0, 255.0, 1.0) };

/// `top` painted over `bottom` (alpha compositing).
pub fn over(top: Rgba, bottom: Rgba) -> Rgba {
    let a = top.3 + bottom.3 * (1.0 - top.3);
    let mix = |t: f64, b: f64| if a == 0.0 { 0.0 } else { (t * top.3 + b * bottom.3 * (1.0 - top.3)) / a };
    (mix(top.0, bottom.0), mix(top.1, bottom.1), mix(top.2, bottom.2), a)
}

/// `alpha(color, factor)` of GTK CSS: the colour's own alpha times `factor`.
pub fn scaled(c: Rgba, factor: f64) -> Rgba {
    (c.0, c.1, c.2, c.3 * factor)
}

/// "#rrggbb" as an opaque colour.
pub fn hex(s: &str) -> Rgba {
    let v = |i: usize| f64::from(u8::from_str_radix(&s[i..i + 2], 16).unwrap_or(0));
    (v(1), v(3), v(5), 1.0)
}

fn luminance(c: Rgba) -> f64 {
    let lin = |v: f64| {
        let v = v / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.0) + 0.7152 * lin(c.1) + 0.0722 * lin(c.2)
}

/// WCAG contrast ratio of two opaque colours.
pub fn contrast(a: Rgba, b: Rgba) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

#[path = "web_palette.rs"]
pub mod web;

#[cfg(test)]
#[path = "gui_probe_theme_tests.rs"]
mod gui_probe_theme;
#[cfg(test)]
#[path = "palette_tests.rs"]
mod tests;
