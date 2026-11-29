//! Recolours the declarations of one element (or one stylesheet rule) for a
//! dark page, given the background and text colour it inherits. This is the
//! per-element step of the DOM walk in `adapt`.

use std::collections::HashMap;

use super::color::{self, Rgb};
use super::css::{self, Decl};
use super::remap;

/// What an element's children inherit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub bg: Rgb,
    pub fg: Rgb,
    /// The author put this element on a dark background (before any change),
    /// so what sits on it was designed for dark and needs no help.
    pub dark_orig: bool,
}

/// The page's colours plus memo tables, since a newsletter repeats a few
/// colours thousands of times.
pub struct Pal {
    pub canvas: Rgb,
    pub fg: Rgb,
    pub link: Rgb,
    text: HashMap<(Rgb, Rgb), Rgb>,
    surf: HashMap<Rgb, Rgb>,
}

impl Pal {
    pub fn new(canvas: Rgb, fg: Rgb, link: Rgb) -> Self {
        Self { canvas, fg, link, text: HashMap::new(), surf: HashMap::new() }
    }

    pub fn root(&self) -> Frame {
        Frame { bg: self.canvas, fg: self.fg, dark_orig: false }
    }

    fn text_on(&mut self, c: Rgb, bg: Rgb) -> Rgb {
        *self.text.entry((c, bg)).or_insert_with(|| remap::text_on(c, bg))
    }

    fn surface(&mut self, c: Rgb) -> Rgb {
        let fg = self.fg;
        *self.surf.entry(c).or_insert_with(|| remap::surface(c, fg))
    }
}

/// An element's colours as written: the legacy attributes and its style.
pub struct Input<'a> {
    pub name: &'a str,
    pub bgcolor: Option<&'a str>,
    pub color: Option<&'a str>,
}

#[derive(Default)]
pub struct Output {
    pub bgcolor: Option<String>,
    pub color: Option<String>,
}

fn find(list: &[Decl], props: &[&str]) -> Option<usize> {
    list.iter().rposition(|d| props.contains(&d.prop.as_str()))
}

/// The colour a value names, unless the value also has an image or gradient.
fn colour_in(value: &str, legacy: bool) -> Option<color::Parsed> {
    if css::has_image(value) {
        return None;
    }
    css::tokens(value).into_iter().find_map(|(a, b)| color::parse(&value[a..b], legacy))
}

/// Swaps the colour token of `d` for `hex`.
fn put(d: &mut Decl, hex: &str) {
    if let Some(v) = css::replace_token(&d.value, |t| color::parse(t, false).map(|_| hex.to_string())) {
        d.value = v;
    }
}

fn is_border_colour(prop: &str) -> bool {
    prop == "border" || prop.starts_with("border-") && !["radius", "width", "style", "spacing", "collapse", "image"].iter().any(|s| prop.contains(s))
}

/// A quote bar or a rule at least 2px wide on a side: worth keeping visible.
fn is_meaningful(name: &str, prop: &str, value: &str) -> bool {
    let wide = css::tokens(value).iter().any(|&(a, b)| value[a..b].strip_suffix("px").and_then(|n| n.parse::<f64>().ok()).is_some_and(|w| w >= 2.0));
    name == "blockquote" || (wide && (prop.contains("left") || prop.contains("right")))
}

/// Recolours `list` (the element's style) in place and returns the frame its
/// children inherit, plus rewrites for its `bgcolor` / `color` attributes.
pub fn paint(inp: &Input, list: &mut Vec<Decl>, parent: &Frame, pal: &mut Pal) -> (Frame, Output) {
    let mut out = Output::default();
    let mut bg = parent.bg;
    let mut own_bg = false;
    let mut dark_orig = parent.dark_orig;

    // Backgrounds first: the text colours are judged against the result.
    let style_bg = find(list, &["background-color", "background"]);
    let from_style = style_bg.and_then(|i| colour_in(&list[i].value, false).map(|p| (i, p)));
    let from_attr = inp.bgcolor.and_then(|v| color::parse(v, true));
    let declared = from_style.map(|(_, p)| p).or(from_attr);

    if let Some(p) = declared {
        own_bg = true;
        if p.alpha == 1.0 {
            dark_orig = !remap::is_light(p.rgb);
        }
        // NOTE: translucent colours are overlays; they stay as written and only tint the inherited background.
        bg = if p.alpha < 1.0 {
            p.rgb.over(p.alpha, parent.bg)
        } else if remap::is_light(p.rgb) {
            pal.surface(p.rgb)
        } else {
            p.rgb
        };
        let hex = bg.hex();
        if p.alpha == 1.0 && bg != p.rgb {
            if let Some((i, _)) = from_style {
                put(&mut list[i], &hex);
            }
            if from_attr.is_some_and(|a| a.alpha == 1.0 && a.rgb != bg) {
                out.bgcolor = Some(hex);
            }
        }
    }

    // Text.
    let style_fg = find(list, &["color"]);
    let from_style = style_fg.and_then(|i| colour_in(&list[i].value, false).map(|p| (i, p)));
    let declared = from_style.map(|(_, p)| p).or(inp.color.and_then(|v| color::parse(v, true)));
    let mut fg = parent.fg;

    if let Some(p) = declared.filter(|p| p.alpha > 0.0) {
        let seen = p.rgb.over(p.alpha, bg);
        fg = pal.text_on(seen, bg);
        if p.alpha < 1.0 && fg == seen {
            fg = p.rgb; // fine as written
        } else if fg != p.rgb {
            let hex = fg.hex();
            if let Some((i, _)) = from_style {
                put(&mut list[i], &hex);
            }
            if inp.color.is_some() {
                out.color = Some(hex);
            }
        }
    } else if inp.name == "a" {
        // Links start from the page's link colour, not the browser's blue.
        fg = pal.text_on(pal.link, bg);
        if fg != pal.link {
            list.push(Decl { prop: "color".into(), value: fg.hex() });
        }
    } else if own_bg {
        fg = pal.text_on(parent.fg, bg);
        if fg != parent.fg {
            list.push(Decl { prop: "color".into(), value: fg.hex() });
        }
    }

    for d in list.iter_mut().filter(|d| is_border_colour(&d.prop)) {
        let Some(p) = colour_in(&d.value, false).filter(|p| p.alpha == 1.0) else { continue };
        let new = if is_meaningful(inp.name, &d.prop, &d.value) {
            remap::strong_border(p.rgb, bg)
        } else if remap::is_light(p.rgb) {
            remap::soft_border(p.rgb, pal.fg)
        } else {
            p.rgb
        };
        if new != p.rgb {
            put(d, &new.hex());
        }
    }

    (Frame { bg, fg, dark_orig }, out)
}
