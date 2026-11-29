//! OKLab / OKLCH conversions (Björn Ottosson) and the WCAG maths the
//! adaptation is checked against. Lightness here is perceptual, so "make it
//! lighter" keeps hue and chroma, unlike HSL.

use super::color::Rgb;

#[derive(Clone, Copy, Debug)]
pub struct Lch {
    /// 0.0 black to 1.0 white.
    pub l: f64,
    pub c: f64,
    /// Radians.
    pub h: f64,
}

fn lin(v: u8) -> f64 {
    let v = f64::from(v) / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn gamma(v: f64) -> f64 {
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// WCAG relative luminance.
pub fn luminance(c: Rgb) -> f64 {
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

/// WCAG contrast ratio (1.0 to 21.0).
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

pub fn to_lch(c: Rgb) -> Lch {
    let (r, g, b) = (lin(c.r), lin(c.g), lin(c.b));
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();

    let big_l = 0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
    let bb = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
    Lch { l: big_l, c: a.hypot(bb), h: bb.atan2(a) }
}

/// Linear sRGB, unclamped (negative or above 1.0 when out of gamut).
fn raw(c: Lch) -> [f64; 3] {
    let (a, b) = (c.c * c.h.cos(), c.c * c.h.sin());
    let l = (c.l + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (c.l - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (c.l - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s,
    ]
}

fn in_gamut(c: Lch) -> bool {
    raw(c).iter().all(|v| (-0.000_5..=1.000_5).contains(v))
}

/// Back to sRGB; out-of-gamut colours lose chroma (not lightness or hue).
pub fn from_lch(mut c: Lch) -> Rgb {
    c.l = c.l.clamp(0.0, 1.0);
    if !in_gamut(c) {
        let (mut lo, mut hi) = (0.0, c.c);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if in_gamut(Lch { c: mid, ..c }) { lo = mid } else { hi = mid }
        }
        c.c = lo;
    }
    let q = |v: f64| (gamma(v.clamp(0.0, 1.0)) * 255.0).round() as u8;
    let [r, g, b] = raw(c);
    Rgb::new(q(r), q(g), q(b))
}
