//! Pure maths of the mailbox pane widths (all in sp, no GTK).
//!
//! Terms: `sidebar` is the folder sidebar, `list` the message list and
//! `thread` the reader. Three regimes, picked by window width:
//!
//! * `Three`: sidebar + list + thread. The thread takes half of the window;
//!   the sidebar and the list share the other half, each capped at its max.
//! * `Two`: the sidebar is an overlay; list and thread split 50:50, the list
//!   capped at `LIST_MAX`.
//! * `Stacked`: list and thread are a navigation stack (one pane at a time).
//!
//! WARN: max widths always win over the 50% rule: when the caps leave room
//! over, the leftover goes to the thread, which then exceeds 50%.

/// The sidebar's width (sp). NOTE: fixed (min == max) so it never jitters
/// while the window is resized; it is also "sidebar_min" in the thresholds.
pub const SIDEBAR_WIDTH: f64 = 260.0;
/// Narrowest the list may be when shown side by side with the thread (about a phone).
pub const LIST_MIN: f64 = 400.0;
/// Widest the list may get, however wide the window is.
pub const LIST_MAX: f64 = 520.0;
/// Narrowest sane thread, which decides when list and thread must stack.
pub const THREAD_MIN: f64 = 360.0;

/// Which panes are on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regime {
    Stacked,
    Two,
    Three,
}

/// Allocated widths of the panes (sp). When stacked, the visible one fills the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Widths {
    pub regime: Regime,
    pub sidebar: f64,
    pub list: f64,
    pub thread: f64,
}

/// Below this window width the sidebar collapses into an overlay.
///
/// Formula: the smallest window width `w` with `SIDEBAR_WIDTH + LIST_MIN +
/// w / 2 <= w` (the thread keeps half the window next to a minimal sidebar
/// and list), i.e. `2 * (SIDEBAR_WIDTH + LIST_MIN)`. The thread (`w / 2`)
/// is then at least as wide as the list, as `w / 2 >= LIST_MIN` holds too.
pub fn overlay_below() -> f64 {
    2.0 * (SIDEBAR_WIDTH + LIST_MIN)
}

/// Below this window width the list and the thread stack: `2 * LIST_MIN`
/// (a 50:50 split must still give the list its minimum), and never a thread
/// narrower than `THREAD_MIN` next to a minimal list.
pub fn stack_below() -> f64 {
    (2.0 * LIST_MIN).max(LIST_MIN + THREAD_MIN)
}

/// The regime and pane widths at window width `w` (sp).
pub fn widths(w: f64) -> Widths {
    if w < stack_below() {
        return Widths { regime: Regime::Stacked, sidebar: 0.0, list: w, thread: w };
    }

    if w < overlay_below() {
        let list = (w / 2.0).clamp(LIST_MIN, LIST_MAX);
        return Widths { regime: Regime::Two, sidebar: 0.0, list, thread: w - list };
    }

    // The sidebar and list share the half the thread leaves over.
    let list = (w / 2.0 - SIDEBAR_WIDTH).clamp(LIST_MIN, LIST_MAX);
    Widths { regime: Regime::Three, sidebar: SIDEBAR_WIDTH, list, thread: w - SIDEBAR_WIDTH - list }
}

/// The list's share of the inner split view (which excludes the overlay
/// sidebar when it is docked), to set as `sidebar-width-fraction`.
pub fn list_fraction(w: f64) -> f64 {
    let v = widths(w);
    match v.regime {
        Regime::Stacked => 0.5,
        _ => v.list / (v.list + v.thread),
    }
}
