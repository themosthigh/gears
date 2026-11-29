//! Keeps the list's share of the inner split view in line with `pane_widths`.
//!
//! NOTE: a static fraction cannot describe the three-panel rule (the thread
//! gets half of the whole window while the inner view excludes the sidebar),
//! so the fraction follows the window width. The min/max widths stay
//! declarative in the view. Only a unit-less fraction is set, and only when
//! the window width changes, so there is no layout feedback loop.

use std::cell::Cell;

use relm4::adw;
use relm4::adw::prelude::*;

use super::pane_widths;

/// Applies `pane_widths::list_fraction` to `inner` now and on every width change.
pub fn track(root: &adw::BreakpointBin, inner: &adw::NavigationSplitView) {
    let last = Cell::new(-1);
    let inner = inner.clone();

    root.add_tick_callback(move |root, _| {
        let px = root.width();
        if px != last.get() && px > 0 {
            last.set(px);

            // Breakpoints and the widths are in sp, which scales with text size.
            let sp = adw::LengthUnit::Sp.from_px(f64::from(px), Some(&root.settings()));
            inner.set_sidebar_width_fraction(pane_widths::list_fraction(sp));
        }

        relm4::gtk::glib::ControlFlow::Continue
    });
}
