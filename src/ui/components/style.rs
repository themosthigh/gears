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
.date-header {
    font-weight: bold;
    font-size: smaller;
    opacity: 0.7;
    padding: 12px 12px 4px 12px;
}
";

#[cfg(test)]
pub fn css() -> &'static str {
    CSS
}

/// Height of a one-row bottom bar (margins included): the list's All / Read /
/// Unread / Starred switcher and the resting reply bar share it, so the two
/// panes' bottoms line up.
pub const BOTTOM_BAR_HEIGHT: i32 = 46;
/// Margin around a bar's controls; the switcher's own height is what remains.
pub const BOTTOM_BAR_PAD: i32 = 6;

/// Call once the display exists (from the root component's `init`).
pub fn install() {
    relm4::set_global_css(CSS);
    super::super::reader::palette::side::install();
}
