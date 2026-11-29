//! Reader-only CSS: the flat, Gmail-like message layout. Colours come from
//! libadwaita named colours so light, dark and high contrast all follow; the
//! alphas are the tokens of `palette`, whose tests keep them readable.

use relm4::adw;
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::palette::*;

/// The reader's rules as one stylesheet.
pub(super) fn css() -> String {
    format!(
        "
.thread-message:not(:first-child) {{
    border-top: 1px solid alpha(@view_fg_color, {DIVIDER_ALPHA});
}}
/* NOTE: the margin keeps the rounded hover, pressed and focus shapes off the pane's edges. */
.thread-head {{
    border-radius: 10px;
    padding: 10px 6px;
    margin: 4px 2px;
}}
.thread-head:hover {{
    background: alpha(@view_fg_color, {HOVER_ALPHA});
}}
.thread-head:active {{
    background: alpha(@view_fg_color, {PRESSED_ALPHA});
}}
.thread-head:focus-visible {{
    outline: 2px solid @accent_color;
    outline-offset: -2px;
}}
/* The sticky copy of an open message's header, over the text scrolling under it. */
.thread-pinned {{
    border-bottom: 1px solid alpha(@view_fg_color, {DIVIDER_ALPHA});
}}
.thread-subject {{
    font-size: 1.25em;
    font-weight: 800;
    padding: 0 8px;
}}
.thread-name {{
    font-weight: 600;
}}
.thread-meta {{
    color: alpha(@view_fg_color, {META_ALPHA});
}}
.fold-chip {{
    min-height: 0;
    min-width: 0;
    padding: 0 10px;
    border-radius: 999px;
    font-size: smaller;
    background: alpha(@view_fg_color, {CHIP_ALPHA});
}}
.fold-chip:hover, .fold-chip:checked {{
    background: alpha(@view_fg_color, {CHIP_HOVER_ALPHA});
}}
.attachment-chip {{
    border: 1px solid alpha(@view_fg_color, 0.2);
    border-radius: 8px;
    padding: 4px 10px;
}}
.images-banner {{
    background: alpha(@warning_bg_color, 0.18);
    border-radius: 6px;
    padding: 4px 10px;
    margin: 0 0 8px 0;
}}
"
    )
}

/// Layers of the reader pane that are painted with the shared surface.
/// NOTE: flat on purpose: no header shadow, no card fill, so the pane reads as one sheet.
pub const LAYERS: [&str; 8] = [
    ".reader-pane",
    ".reader-pane headerbar",
    ".reader-pane .top-bar",
    ".reader-pane .bottom-bar",
    ".reader-pane .view",
    ".reader-pane statuspage",
    ".reader-pane .thread-message",
    ".reader-pane .thread-pinned",
];

/// One rule for every layer in [`LAYERS`], and the flat header and bars.
fn surface_rule() -> String {
    format!(
        "{} {{ background-color: @{SURFACE_NAME}; background-image: none; box-shadow: none; }}
/* NOTE: no border or divider under the header or around the bars; state shows as the icon only. */
.reader-pane headerbar, .reader-pane .top-bar, .reader-pane .bottom-bar {{ border: none; box-shadow: none; }}
.reader-pane headerbar button:checked {{ background: none; box-shadow: none; }}
",
        LAYERS.join(",\n")
    )
}

/// Installs the reader rules once and keeps the surface colour in step with
/// the theme (the system's or the Appearance setting). `root` is the reader's
/// top widget, which scopes the rules to the pane.
pub fn install(root: &impl IsA<gtk::Widget>) {
    root.add_css_class("reader-pane");

    thread_local! {
        static DONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    if DONE.replace(true) {
        return;
    }

    relm4::set_global_css(&format!("{}{}", css(), surface_rule()));

    let provider = gtk::CssProvider::new();
    let apply = {
        let provider = provider.clone();
        move |m: &adw::StyleManager| provider.load_from_string(&define_surface(m.is_dark()))
    };
    let manager = adw::StyleManager::default();
    apply(&manager);
    manager.connect_dark_notify(apply);
    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(&display, &provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    }
}

#[cfg(test)]
pub fn rules() -> String {
    format!("{}{}", css(), surface_rule())
}
