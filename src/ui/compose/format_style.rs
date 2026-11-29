//! CSS of the composer's own surfaces (the inline reply card and the format
//! strip). Colours are libadwaita named colours so light, dark and high
//! contrast follow the theme; the alphas are tokens that the contrast tests
//! in `reader::palette_tests` check.

use std::sync::Once;

use crate::ui::reader::palette::SURFACE_NAME;

/// Background of the format strip, as alpha of the foreground. Icons on it
/// must keep 3:1 and the drop-down text 4.5:1.
pub const STRIP_ALPHA: f64 = 0.07;
/// Hairline around the reply card; decorative, so exempt from the contrast floor.
pub const CARD_BORDER_ALPHA: f64 = 0.18;
/// Underline of the recipient line; it marks an input, so it needs 3:1.
pub const FIELD_LINE_ALPHA: f64 = 0.55;

pub fn css() -> String {
    format!(
        "
.reply-card {{
    background: @{SURFACE_NAME};
    color: @view_fg_color;
    border: 1px solid alpha(@view_fg_color, {CARD_BORDER_ALPHA});
    border-radius: 14px;
    padding: 8px 12px 10px 12px;
}}
/* NOTE: resting, the card is just the click target: no border, no padding,
   square corners, the flat button's own subtle hover. */
.reply-card.resting {{
    border: none;
    border-radius: 0;
    padding: 0;
}}
.reply-rest {{
    border-radius: 0;
    min-height: 0;
    padding: 0 20px;
}}
.reply-addr, .reply-addr:focus {{
    background: none;
    box-shadow: none;
    outline: none;
    border: none;
    border-bottom: 1px solid alpha(@view_fg_color, {FIELD_LINE_ALPHA});
    border-radius: 0;
    min-height: 0;
    padding: 2px 0;
}}
.reply-addr.error {{
    border-bottom-color: @error_color;
}}
.format-strip {{
    background: alpha(@view_fg_color, {STRIP_ALPHA});
    border-radius: 999px;
    padding: 2px 8px;
}}
"
    )
}

/// Installs the rules once; later calls do nothing.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| relm4::set_global_css(&css()));
}
