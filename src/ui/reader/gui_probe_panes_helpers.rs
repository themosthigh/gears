//! Helpers of the panes probe: pumping the main loop, reading pixels, walking widgets.

use std::time::{Duration, Instant};

use relm4::adw::prelude::*;
use relm4::gtk;

use crate::ui::reader::palette::hex;

pub(super) fn pump(for_: Duration) {
    let end = Instant::now() + for_;
    while Instant::now() < end {
        gtk::glib::MainContext::default().iteration(false);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The colour at (x, y) of `w` as rendered, 0..255 per channel.
pub(super) fn pixel(w: &gtk::Widget, x: i32, y: i32) -> (u8, u8, u8) {
    let paintable = gtk::WidgetPaintable::new(Some(w));
    let (pw, ph) = (paintable.intrinsic_width(), paintable.intrinsic_height());
    let snap = gtk::Snapshot::new();
    gtk::gdk::prelude::PaintableExt::snapshot(&paintable, snap.upcast_ref::<gtk::gdk::Snapshot>(), f64::from(pw), f64::from(ph));
    let node = snap.to_node().expect("something is drawn");
    let renderer = w.native().and_then(|n| n.renderer()).expect("a renderer");
    let tex = renderer.render_texture(&node, None);
    let mut data = vec![0u8; (tex.width() * tex.height() * 4) as usize];
    tex.download(&mut data, (tex.width() * 4) as usize);
    let i = ((y.clamp(0, tex.height() - 1) * tex.width() + x.clamp(0, tex.width() - 1)) * 4) as usize;
    (data[i + 2], data[i + 1], data[i]) // BGRA
}

pub(super) fn find_stack(w: &gtk::Widget, page: &str) -> Option<gtk::Stack> {
    if let Some(s) = w.downcast_ref::<gtk::Stack>().filter(|s| s.child_by_name(page).is_some() && s.child_by_name("idle").is_some()) {
        return Some(s.clone());
    }
    let mut c = w.first_child();
    while let Some(child) = c {
        if let Some(s) = find_stack(&child, page) {
            return Some(s);
        }
        c = child.next_sibling();
    }
    None
}

/// First widget under `w` whose type is `T` and that matches `pred`.
pub(super) fn find<T: IsA<gtk::Widget>>(w: &gtk::Widget, pred: &dyn Fn(&T) -> bool) -> Option<T> {
    if let Some(t) = w.downcast_ref::<T>().filter(|t| pred(t)) {
        return Some(t.clone());
    }
    let mut c = w.first_child();
    while let Some(child) = c {
        if let Some(t) = find(&child, pred) {
            return Some(t);
        }
        c = child.next_sibling();
    }
    None
}

/// A toggle that is not the inside of a menu button (which is one).
pub(super) fn is_real_toggle(t: &gtk::ToggleButton) -> bool {
    t.parent().is_some_and(|p| !p.is::<gtk::MenuButton>())
}

pub(super) trait Ancestors {
    fn ancestors_named(&self, css: &str) -> bool;
}

impl Ancestors for gtk::Widget {
    fn ancestors_named(&self, css: &str) -> bool {
        let mut p = self.parent();
        while let Some(w) = p {
            if w.css_name() == css {
                return true;
            }
            p = w.parent();
        }
        false
    }
}

/// Every button of a header is flat: the default look has a background that would read as a pressed state.
pub(super) fn assert_flat(bar: &gtk::Widget, what: &str) {
    let mut n = 0;
    let mut walk = vec![bar.clone()];
    while let Some(w) = walk.pop() {
        // Window controls and a menu button's inner toggle are not ours to style.
        let internal = w.ancestor(gtk::MenuButton::static_type()).is_some_and(|m| m != w)
            || w.ancestors_named("windowcontrols")
            || !w.is_mapped();
        if (w.is::<gtk::Button>() || w.is::<gtk::MenuButton>()) && !internal {
            n += 1;
            assert!(w.has_css_class("flat"), "{what}: a header button is not flat: {:?}", w.css_classes());
        }
        let mut c = w.first_child();
        while let Some(child) = c {
            walk.push(child.clone());
            c = child.next_sibling();
        }
    }
    assert!(n > 0, "{what} has buttons");
}

/// Widgets of CSS node `name` (e.g. "headerbar") under `w`.
pub(super) fn nodes(w: &gtk::Widget, name: &str, out: &mut Vec<gtk::Widget>) {
    if w.css_name() == name {
        out.push(w.clone());
    }
    let mut c = w.first_child();
    while let Some(child) = c {
        nodes(&child, name, out);
        c = child.next_sibling();
    }
}

/// The rows just above and below the bottom edge of `bar` must all be the pane's colour: no line.
pub(super) fn assert_no_line(root: &gtk::Widget, bar: &gtk::Widget, x: f32, want: (u8, u8, u8), what: &str) {
    let b = bar.compute_bounds(root).expect("bounds");
    for dy in -2..=2 {
        let y = (b.y() + b.height()) as i32 + dy;
        let got = pixel(root, x as i32, y);
        println!("PROBE under {what} (dy {dy}): {got:?}");
        assert_eq!(got, want, "a line under the {what} at dy {dy}");
    }
}

pub(super) fn rgb_of(token: &str) -> (u8, u8, u8) {
    let c = hex(token);
    (c.0 as u8, c.1 as u8, c.2 as u8)
}


/// The rendered pixels of `w` alone, to tell two frames of an animation apart.
pub(super) fn grab(w: &gtk::Widget) -> Vec<u8> {
    let paintable = gtk::WidgetPaintable::new(Some(w));
    let snap = gtk::Snapshot::new();
    gtk::gdk::prelude::PaintableExt::snapshot(&paintable, snap.upcast_ref::<gtk::gdk::Snapshot>(), f64::from(paintable.intrinsic_width()), f64::from(paintable.intrinsic_height()));
    // Nothing to draw yet: an empty frame.
    let Some(node) = snap.to_node() else { return vec![] };
    let renderer = w.native().and_then(|n| n.renderer()).expect("a renderer");
    let tex = renderer.render_texture(&node, None);
    let mut data = vec![0u8; (tex.width() * tex.height() * 4) as usize];
    tex.download(&mut data, (tex.width() * 4) as usize);
    data
}
