// DUMMY
//! The few CSS rules libadwaita's own style classes do not cover.

const CSS: &str = "
.count-badge {
    background: alpha(currentColor, 0.12);
    border-radius: 999px;
    padding: 0 7px;
    font-size: smaller;
    font-weight: bold;
}
/* NOTE: the stock flat button pads 10px on each side, which on top of the headerbar's own
   margin leaves the avatar far from the edge of the sidebar. */
.account-switcher {
    padding: 3px 8px 3px 3px;
    min-height: 0;
}
.quote-block {
    background: alpha(currentColor, 0.06);
    border-radius: 12px;
    padding: 10px 14px;
}
.reply-pill {
    background: @card_bg_color;
    border: 1px solid alpha(currentColor, 0.12);
    border-radius: 16px;
    padding: 6px;
}
.reply-pill.multi {
    border-radius: 14px;
}
.reply-text, .reply-text text {
    background: transparent;
}
.row-checked {
    background: alpha(@accent_bg_color, 0.14);
}
.date-header {
    font-weight: bold;
    font-size: smaller;
    opacity: 0.7;
    padding: 12px 12px 4px 12px;
}
";

/// Call once the display exists (from the root component's `init`).
pub fn install() {
    relm4::set_global_css(CSS);
}
