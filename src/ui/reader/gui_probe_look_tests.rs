//! Needs a display: `cargo test gui_probe_look -- --ignored --nocapture`
//!
//! Renders the real sidebar header to PNG files (see `OUT`) in every state of
//! the refresh button, and checks the pixels: no fill, a visible glyph.

use std::sync::Arc;
use std::time::Duration;

use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;
use relm4::prelude::*;

use super::*;
use crate::mail::SampleSource;
use crate::ui::reader::palette::{self, hex};
use crate::ui::sidebar::Sidebar;

#[path = "gui_probe_panes_helpers.rs"]
mod helpers;

const OUT: &str = "/tmp/claude-1000/-home-n00b-Projects-experimental-gears/f85a13ac-152d-4237-ac12-30efe0c6579a/scratchpad/look";

/// Renders `w` (a window's child) and saves it; returns (BGRA bytes, width, height).
fn shot(w: &gtk::Widget, name: &str) -> (Vec<u8>, i32, i32) {
    let paintable = gtk::WidgetPaintable::new(Some(w));
    let snap = gtk::Snapshot::new();
    gtk::gdk::prelude::PaintableExt::snapshot(&paintable, snap.upcast_ref::<gtk::gdk::Snapshot>(), f64::from(paintable.intrinsic_width()), f64::from(paintable.intrinsic_height()));
    let node = snap.to_node().expect("something is drawn");
    let tex = w.native().and_then(|n| n.renderer()).expect("a renderer").render_texture(&node, None);
    let _ = std::fs::create_dir_all(OUT);
    let _ = tex.save_to_png(format!("{OUT}/{name}.png"));
    let mut data = vec![0u8; (tex.width() * tex.height() * 4) as usize];
    tex.download(&mut data, (tex.width() * 4) as usize);
    (data, tex.width(), tex.height())
}

fn rgb(d: &[u8], w: i32, x: i32, y: i32) -> (u8, u8, u8) {
    let i = ((y * w + x) * 4) as usize;
    (d[i + 2], d[i + 1], d[i])
}

fn diff(a: (u8, u8, u8), b: (u8, u8, u8)) -> i32 {
    (i32::from(a.0) - i32::from(b.0)).abs().max((i32::from(a.1) - i32::from(b.1)).abs()).max((i32::from(a.2) - i32::from(b.2)).abs())
}

#[test]
#[ignore = "needs a display"]
fn gui_probe_look_of_the_refresh_button() {
    adw::init().expect("display");
    install();
    let nav = Sidebar::builder().launch(Arc::new(SampleSource)).detach();
    let win = gtk::Window::new();
    win.set_child(Some(nav.widget()));
    win.set_default_size(300, 160);
    win.present();

    for (name, scheme, dark) in [("light", adw::ColorScheme::ForceLight, false), ("dark", adw::ColorScheme::ForceDark, true)] {
        adw::StyleManager::default().set_color_scheme(scheme);
        helpers::pump(Duration::from_secs(1));
        let root: gtk::Widget = nav.widget().clone().upcast();
        let button = helpers::find::<gtk::Button>(&root, &|b| b.tooltip_text().is_some_and(|t| t.starts_with("Refresh"))).expect("button");
        let pane = {
            let c = hex(colours(SIDEBAR_CLASS, dark).0);
            (c.0 as u8, c.1 as u8, c.2 as u8)
        };
        let fg = {
            let c = hex(colours(SIDEBAR_CLASS, dark).1);
            (c.0 as u8, c.1 as u8, c.2 as u8)
        };

        // Where the glyph is, and a point inside the button's box but off the glyph.
        let probe = |tag: &str, expect_glyph: bool| {
            let (d, w, _) = shot(&root, &format!("{name}-{tag}"));
            let b = button.compute_bounds(&root).expect("bounds");
            let (x0, y0, bw, bh) = (b.x() as i32, b.y() as i32, b.width() as i32, b.height() as i32);
            let edge = rgb(&d, w, x0 + 3, y0 + bh / 2);
            // The most different pixel in the central third is the glyph.
            let (mut best, mut at) = (0, edge);
            for y in y0 + bh / 3..y0 + 2 * bh / 3 {
                for x in x0 + bw / 3..x0 + 2 * bw / 3 {
                    let p = rgb(&d, w, x, y);
                    if diff(p, edge) > best {
                        (best, at) = (diff(p, edge), p);
                    }
                }
            }
            // WCAG component contrast of the strongest glyph pixel against the pane.
            let ratio = palette::contrast((f64::from(at.0), f64::from(at.1), f64::from(at.2), 1.0), (f64::from(edge.0), f64::from(edge.1), f64::from(edge.2), 1.0));
            println!("PROBE {name} {tag}: button edge {edge:?} (pane {pane:?}, fg {fg:?}), strongest glyph contrast {ratio:.1}:1 (max channel diff {best}), button box {x0},{y0} {bw}x{bh}");
            (edge, ratio, expect_glyph)
        };

        let mut seen = vec![probe("1-idle", true)];

        button.emit_clicked();
        seen.push(probe("2-just-clicked", false));
        for (i, ms) in [80u64, 130, 130, 150].iter().enumerate() {
            helpers::pump(Duration::from_millis(*ms));
            // NOTE: the spinner fades in over its first moments, so the first frames may be faint.
            seen.push(probe(&format!("3-spinning-{i}"), i > 0));
        }
        helpers::pump(Duration::from_millis(1500));
        seen.push(probe("4-after", true));

        // Hover, pressed and keyboard focus.
        for (tag, flags) in [("5-hover", gtk::StateFlags::PRELIGHT), ("6-pressed", gtk::StateFlags::PRELIGHT | gtk::StateFlags::ACTIVE), ("7-focus", gtk::StateFlags::FOCUSED | gtk::StateFlags::FOCUS_VISIBLE)] {
            button.set_state_flags(flags, false);
            helpers::pump(Duration::from_millis(250));
            let (edge, _, _) = probe(tag, true);
            println!("PROBE {name} {tag}: edge differs from pane by {}", diff(edge, pane));
            button.unset_state_flags(flags);
            helpers::pump(Duration::from_millis(250));
        }
        seen.push(probe("8-after-states", true));

        for (edge, best, glyph) in seen {
            // NOTE: a level or two of slack for a fading hover; a real fill is 14+ levels away.
            assert!(diff(edge, pane) <= 3, "{name}: the button has a fill: {edge:?} vs {pane:?}");
            assert!(!glyph || best >= 3.0, "{name}: no visible glyph ({best:.1}:1, needs 3:1)");
        }
    }
}
