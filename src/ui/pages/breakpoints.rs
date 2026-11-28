// DUMMY
//! Responsive collapse of the mailbox panes.

use relm4::adw;
use relm4::adw::prelude::*;

/// Collapses the sidebar (and optionally the list/reader pair) below `width`.
///
/// NOTE: every breakpoint sets everything it needs instead of relying on a
/// wider one also being active: libadwaita applies a single matching
/// breakpoint at a time, so a narrow one that only touched the inner view
/// would un-collapse the sidebar.
pub fn add_collapse_breakpoint(
    root: &adw::BreakpointBin,
    width: &str,
    outer: &adw::OverlaySplitView,
    inner: Option<&adw::NavigationSplitView>,
) {
    let Ok(cond) = adw::BreakpointCondition::parse(&format!("max-width: {width}")) else {
        return;
    };

    let bp = adw::Breakpoint::new(cond);
    bp.add_setter(outer, "collapsed", Some(&true.to_value()));
    // WARN: without this, narrowing while the sidebar is shown pops the
    // overlay open over the content. The previous value comes back on widening.
    bp.add_setter(outer, "show-sidebar", Some(&false.to_value()));
    if let Some(inner) = inner {
        bp.add_setter(inner, "collapsed", Some(&true.to_value()));
    }
    root.add_breakpoint(bp);
}
