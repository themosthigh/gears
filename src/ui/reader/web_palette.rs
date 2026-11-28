//! Colours of the message page (inside the web view), per canvas: the theme's
//! own dark one, or the white paper designed mail is shown on. Shared by the
//! CSS and the contrast tests in `palette_tests`.

/// Text, chip, chip hover and focus ring on a light canvas.
pub const LIGHT: Scheme = Scheme { text: "#1f1f1f", chip: "#e4e4e4", chip_hover: "#d2d2d2", focus: "#0b5cc2" };
/// The same on the dark theme's canvas.
pub const DARK: Scheme = Scheme { text: "#f2f2f2", chip: "#3d3d3d", chip_hover: "#505050", focus: "#81d0ff" };

/// Left rule of a quote. 3:1 against white and against the dark canvas.
pub const QUOTE_BORDER: &str = "#8c8c8c";

pub struct Scheme {
    pub text: &'static str,
    pub chip: &'static str,
    pub chip_hover: &'static str,
    pub focus: &'static str,
}

/// The "•••" chip that folds quoted replies (see `quote::html`): a native
/// `<details>`, so it works without script and by keyboard.
pub fn fold_css(dark: bool) -> String {
    let c = if dark { &DARK } else { &LIGHT };
    format!(
        "details.gears-fold>summary{{display:inline-block;list-style:none;cursor:pointer;\
         padding:0 10px;margin:4px 0;border-radius:999px;background:{};color:{};font-size:11px;\
         line-height:18px;letter-spacing:1px;user-select:none}}\
         details.gears-fold>summary::-webkit-details-marker{{display:none}}\
         details.gears-fold>summary:hover,details.gears-fold[open]>summary{{background:{}}}\
         details.gears-fold>summary:focus-visible{{outline:2px solid {};outline-offset:1px}}",
        c.chip, c.text, c.chip_hover, c.focus
    )
}
