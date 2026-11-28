//! Reader-only CSS: the flat, Gmail-like message layout. Colours come from
//! libadwaita named colours so light, dark and high contrast all follow; the
//! alphas are the tokens of `palette`, whose tests keep them readable.

use std::sync::Once;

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
.thread-details-toggle {{
    min-width: 0;
    min-height: 0;
    padding: 0 4px;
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

/// Installs the reader rules once; later calls do nothing.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| relm4::set_global_css(&css()));
}
