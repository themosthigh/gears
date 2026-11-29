//! An independent contrast check for tests: walks adapted markup with the
//! scanner and reads each element's colours straight from its attributes,
//! without using `paint`, so a bug there cannot hide itself.

use super::color::{self, Rgb};
use super::css;
use super::oklab::contrast;
use super::scan::{self, Tok};
use super::{CANVAS, LINK, TEXT};
use std::time::{Duration, Instant};

/// (what, ratio) for every element that directly holds text.
pub fn text_pairs(html: &str) -> Vec<(String, f64)> {
    let toks = scan::scan(html, 100_000, Instant::now() + Duration::from_secs(5)).expect("scans");
    let mut stack: Vec<(String, Rgb, Rgb)> = vec![];
    let mut out = vec![];

    for tok in toks {
        match tok {
            Tok::Tag(t) if t.closing => {
                if let Some(at) = stack.iter().rposition(|(n, ..)| *n == t.name) {
                    stack.truncate(at);
                }
            }
            Tok::Tag(t) => {
                let (pbg, pfg) = stack.last().map_or((CANVAS, TEXT), |s| (s.1, s.2));
                let decls = t.attr("style").map(css::decls).unwrap_or_default();
                let get = |props: &[&str]| decls.iter().rev().find(|d| props.contains(&d.prop.as_str())).and_then(|d| solid(&d.value, false));

                let bg = get(&["background-color", "background"]).or_else(|| t.attr("bgcolor").and_then(|v| solid(v, true))).unwrap_or(pbg);
                let own = get(&["color"]).or_else(|| t.attr("color").and_then(|v| solid(v, true)));
                let fg = own.map(|c| c.over(1.0, bg)).unwrap_or(if t.name == "a" { LINK } else { pfg });
                if !t.is_void() {
                    stack.push((t.name.clone(), bg, fg));
                }
            }
            Tok::Text(x) if !x.trim().is_empty() => {
                if let Some((n, bg, fg)) = stack.last() {
                    out.push((format!("<{n}> {fg:?} on {bg:?}"), contrast(*fg, *bg)));
                }
            }
            _ => {}
        }
    }
    out
}

/// Opaque colour of a value (translucent ones are tested separately).
fn solid(v: &str, legacy: bool) -> Option<Rgb> {
    css::tokens(v).into_iter().find_map(|(a, b)| color::parse(&v[a..b], legacy)).filter(|p| p.alpha == 1.0).map(|p| p.rgb)
}
