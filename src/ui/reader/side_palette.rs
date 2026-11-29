//! Fixed greys of the two left panes (the sidebar and the message list).
//!
//! libadwaita swaps `@sidebar_bg_color`, `@view_bg_color` and friends as the
//! window collapses or is resized, which made these panes change shade. They
//! therefore use only the tokens below (`@gears_sidebar_bg`, ...), plain greys
//! with alphas of their own foreground for hover, selection and pressed.
//! Header bars carry no border, divider or shadow. `side_palette_tests` keeps text at WCAG AA and fails if theme
//! colours creep back into the rules.

use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::{HOVER_ALPHA, META_ALPHA, PRESSED_ALPHA};

/// Style classes added to the root widget of each pane.
pub const SIDEBAR_CLASS: &str = "gears-sidebar";
pub const LIST_CLASS: &str = "gears-list";

pub const SIDEBAR_BG_LIGHT: &str = "#ebebeb";
pub const SIDEBAR_BG_DARK: &str = "#262626";
pub const SIDEBAR_FG_LIGHT: &str = "#1e1e1e";
pub const SIDEBAR_FG_DARK: &str = "#f0f0f0";
pub const LIST_BG_LIGHT: &str = "#f5f5f5";
pub const LIST_BG_DARK: &str = "#202020";
pub const LIST_FG_LIGHT: &str = "#1e1e1e";
pub const LIST_FG_DARK: &str = "#f0f0f0";

/// A selected or ticked row, as alpha of the pane's foreground.
pub const SELECTED_ALPHA: f64 = 0.12;
/// Small bold date headings of the list; text, so it stays above 4.5:1.
pub const HEADING_ALPHA: f64 = 0.75;
/// Keyboard focus ring of a row; a component, so it needs 3:1.
pub const FOCUS_ALPHA: f64 = 0.75;

/// (class, colour name of the background, of the foreground) of each pane.
pub const PANES: [(&str, &str, &str); 2] = [
    (SIDEBAR_CLASS, "gears_sidebar_bg", "gears_sidebar_fg"),
    (LIST_CLASS, "gears_list_bg", "gears_list_fg"),
];

/// Background and foreground of a pane's tokens, by class and theme.
pub fn colours(class: &str, dark: bool) -> (&'static str, &'static str) {
    match (class == SIDEBAR_CLASS, dark) {
        (true, false) => (SIDEBAR_BG_LIGHT, SIDEBAR_FG_LIGHT),
        (true, true) => (SIDEBAR_BG_DARK, SIDEBAR_FG_DARK),
        (false, false) => (LIST_BG_LIGHT, LIST_FG_LIGHT),
        (false, true) => (LIST_BG_DARK, LIST_FG_DARK),
    }
}

/// `@define-color` lines for the current theme; reloaded when it flips.
pub fn define(dark: bool) -> String {
    PANES
        .iter()
        .map(|(class, bg, fg)| {
            let (b, f) = colours(class, dark);
            format!("@define-color {bg} {b};\n@define-color {fg} {f};\n")
        })
        .collect()
}

/// The rules of one pane: every layer paints the token, rows and dividers are
/// alphas of the foreground.
fn pane_css((c, bg, fg): (&str, &str, &str)) -> String {
    let layers = [
        "", " headerbar", " .top-bar", " .bottom-bar", " scrolledwindow", " viewport", " statuspage",
        " searchbar", " searchbar > revealer > box",
    ]
    .map(|l| format!(".{c}{l}"))
    .join(",\n");
    let row = format!(".{c} .navigation-sidebar row");

    format!(
        "
{layers} {{
    background-color: @{bg};
    background-image: none;
    box-shadow: none;
    color: @{fg};
}}
/* NOTE: bars are flat on purpose: no border, divider or shadow under any header. */
.{c} headerbar, .{c} .top-bar, .{c} .bottom-bar, .{c} searchbar {{ border: none; box-shadow: none; }}
/* A header button never keeps a background; state shows as the icon only. */
.{c} headerbar button:checked {{ background: none; box-shadow: none; }}
.{c} .navigation-sidebar {{ background: transparent; }}
{row} {{ color: @{fg}; }}
{row}:hover {{ background-color: alpha(@{fg}, {HOVER_ALPHA}); }}
{row}:selected, {row}:selected:hover, .{c} .row-checked {{ background-color: alpha(@{fg}, {SELECTED_ALPHA}); color: @{fg}; }}
{row}:active {{ background-color: alpha(@{fg}, {PRESSED_ALPHA}); }}
{row}:focus-visible {{ outline: 2px solid alpha(@{fg}, {FOCUS_ALPHA}); outline-offset: -2px; }}
/* NOTE: `.dim-label` is 0.55 opacity (about 3.3:1); text keeps AA here. */
.{c} .dim-label {{ opacity: 1; color: alpha(@{fg}, {META_ALPHA}); }}
.{c} .date-header {{ opacity: 1; color: alpha(@{fg}, {HEADING_ALPHA}); }}
"
    )
}

/// Both panes' rules as one stylesheet.
pub fn css() -> String {
    PANES.iter().map(|p| pane_css(*p)).collect()
}

/// Installs the rules and keeps the token colours in step with the theme (the
/// system's or the Appearance setting). Later calls do nothing.
pub fn install() {
    thread_local! {
        static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if DONE.replace(true) {
        return;
    }
    relm4::set_global_css(&css());

    let provider = gtk::CssProvider::new();
    let apply = {
        let provider = provider.clone();
        move |m: &adw::StyleManager| provider.load_from_string(&define(m.is_dark()))
    };
    let manager = adw::StyleManager::default();
    apply(&manager);
    manager.connect_dark_notify(apply);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

#[cfg(test)]
#[path = "side_palette_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "gui_probe_panes_tests.rs"]
mod gui_probe_panes;
#[cfg(test)]
#[path = "gui_probe_stall_tests.rs"]
mod gui_probe_stall;
#[cfg(test)]
#[path = "gui_probe_look_tests.rs"]
mod gui_probe_look;
