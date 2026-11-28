//! Reader-only CSS: the flat, Gmail-like message layout. Colours come from
//! libadwaita named colours so light, dark and high contrast all follow.

use std::sync::Once;

pub(super) const CSS: &str = "
.thread-message {
    background: transparent;
    border-radius: 0;
    box-shadow: none;
}
.thread-message:not(:first-child) {
    border-top: 1px solid @borders;
}
.thread-message.collapsed .thread-head:hover {
    background: alpha(currentColor, 0.05);
}
.thread-head {
    border-radius: 0;
}
.attachment-chip {
    border: 1px solid @borders;
    border-radius: 8px;
    padding: 4px 10px;
}
.images-banner {
    background: alpha(@warning_bg_color, 0.18);
    border-radius: 6px;
    padding: 4px 10px;
    margin: 0 0 8px 0;
}
";

/// Installs the reader rules once; later calls do nothing.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| relm4::set_global_css(CSS));
}
