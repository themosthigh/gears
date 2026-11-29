//! Sorts a sanitised message into one of three kinds, from the author's
//! colour signals alone (inline `style`, `bgcolor`, `color`, `<style>` rules):
//!
//! - `Plain`: no text or background colours at all; the theme's own colours do.
//! - `Adaptable`: a few colours; the transform in `adapt` can recolour them.
//! - `Designed`: gradients, background images, many backgrounds, or wide
//!   banners on light backgrounds; kept as authored on a light paper card.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use super::color::{self, Rgb};
use super::css::{self, Decl};
use super::remap;
use super::scan::{self, Tok};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Plain,
    Adaptable,
    Designed,
}

/// What the scan counted; kept so tests (and logs) can say why.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub text_colours: usize,
    pub bg_elements: usize,
    pub light_bgs: usize,
    pub distinct_bgs: usize,
    pub bg_images: usize,
    pub wide_images: usize,
}

/// More than this many elements with their own background, or more distinct
/// ones than `MAX_BGS`, is a layout built from coloured blocks.
const MAX_BG_ELEMENTS: usize = 12;
const MAX_BGS: usize = 5;
/// An image at least this wide (px) is a banner or hero.
const WIDE: u32 = 480;
/// Input past this is not analysed (the transform would refuse it too).
const MAX_BYTES: usize = 400_000;

fn note_decls(list: &[Decl], s: &mut Stats, bgs: &mut HashSet<Rgb>) {
    for d in list {
        match d.prop.as_str() {
            "color" if colour(&d.value).is_some_and(|p| p.alpha > 0.0) => s.text_colours += 1,
            "background" | "background-color" | "background-image" => {
                if css::has_image(&d.value) {
                    s.bg_images += 1;
                }
                if let Some(p) = colour(&d.value).filter(|p| p.alpha > 0.0) {
                    note_bg(p.rgb, s, bgs);
                }
            }
            _ => {}
        }
    }
}

fn colour(value: &str) -> Option<color::Parsed> {
    css::tokens(value).into_iter().find_map(|(a, b)| color::parse(&value[a..b], false))
}

fn note_bg(c: Rgb, s: &mut Stats, bgs: &mut HashSet<Rgb>) {
    s.bg_elements += 1;
    s.light_bgs += usize::from(remap::is_light(c));
    bgs.insert(c);
}

pub fn analyse(html: &str) -> (Kind, Stats) {
    let mut s = Stats::default();
    if html.len() > MAX_BYTES {
        return (Kind::Designed, s);
    }
    let deadline = Instant::now() + Duration::from_millis(250);
    let Some(toks) = scan::scan(html, 40_000, deadline) else { return (Kind::Designed, s) };

    let mut bgs = HashSet::new();
    for tok in toks {
        match tok {
            Tok::Style(sheet) => {
                css::map_blocks(sheet, |list| note_decls(list, &mut s, &mut bgs));
            }
            Tok::Tag(tag) if !tag.closing => {
                if let Some(style) = tag.attr("style") {
                    note_decls(&css::decls(style), &mut s, &mut bgs);
                }
                if let Some(p) = tag.attr("bgcolor").and_then(|v| color::parse(v, true)).filter(|p| p.alpha > 0.0) {
                    note_bg(p.rgb, &mut s, &mut bgs);
                }
                if tag.attr("color").and_then(|v| color::parse(v, true)).is_some_and(|p| p.alpha > 0.0) {
                    s.text_colours += 1;
                }
                let wide = tag.attr("width").and_then(|w| w.trim().parse::<u32>().ok()).is_some_and(|w| w >= WIDE);
                s.wide_images += usize::from(tag.name == "img" && wide);
            }
            _ => {}
        }
    }
    s.distinct_bgs = bgs.len();

    let designed = s.bg_images > 0
        || s.bg_elements > MAX_BG_ELEMENTS
        || s.distinct_bgs > MAX_BGS
        || (s.wide_images >= 2 && s.light_bgs > 0);
    let kind = if designed {
        Kind::Designed
    } else if s.text_colours + s.bg_elements == 0 {
        Kind::Plain
    } else {
        Kind::Adaptable
    };
    (kind, s)
}

#[cfg(test)]
#[path = "analyse_tests.rs"]
mod tests;
