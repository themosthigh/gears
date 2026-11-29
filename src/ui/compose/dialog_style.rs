//! CSS of the new-message window: the reader's surface token under the
//! header and the body, flat bars, the field labels and the drop scrim.
//! Colours are the shared tokens and libadwaita names, so light and dark
//! follow the theme; `dialog_style_tests` checks every pair against WCAG AA.

use std::sync::Once;

use crate::ui::reader::palette::{META_ALPHA, SURFACE_NAME};

/// Class of the window itself.
pub const WINDOW_CLASS: &str = "compose-dialog";
/// Opacity of the "Drop files to attach" scrim over the window's content.
// NOTE: high on purpose; the label must stay readable over any text beneath.
pub const SCRIM_ALPHA: f64 = 0.92;

pub fn css() -> String {
    format!(
        "
/* WARN: the window node itself keeps libadwaita's shadow, border and rounded
   corners: never set box-shadow, border or border-radius on `.{WINDOW_CLASS}`. */
.{WINDOW_CLASS} {{
    background-color: @{SURFACE_NAME};
    background-image: none;
    color: @view_fg_color;
}}
.{WINDOW_CLASS} headerbar, .{WINDOW_CLASS} .compose-body {{
    background-color: @{SURFACE_NAME};
    background-image: none;
    box-shadow: none;
    color: @view_fg_color;
}}
/* NOTE: no border, divider or shadow under the header; state shows as the icon only. */
.{WINDOW_CLASS} headerbar {{ border: none; box-shadow: none; }}
.{WINDOW_CLASS} headerbar button:checked {{ background: none; box-shadow: none; }}
.compose-label {{
    color: alpha(@view_fg_color, {META_ALPHA});
}}
.compose-link {{
    min-height: 0;
    padding: 2px 8px;
    color: @accent_color;
}}
.drop-scrim {{
    background-color: alpha(@{SURFACE_NAME}, {SCRIM_ALPHA});
    border: 2px dashed @accent_color;
    border-radius: 14px;
    margin: 10px;
    color: @view_fg_color;
    font-weight: bold;
    font-size: larger;
}}
"
    )
}

/// Installs the rules once; later calls do nothing.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| relm4::set_global_css(&css()));
    super::format_style::install();
}

#[cfg(test)]
#[path = "dialog_style_tests.rs"]
mod tests;
