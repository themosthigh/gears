//! Prints the theme colours the contrast tests in `palette_tests` assume, so
//! a libadwaita update that moves them is noticed. Needs a display:
//! `GDK_BACKEND=broadway cargo test gui_probe_theme -- --ignored --nocapture`

use relm4::adw;
use relm4::adw::prelude::*;
use relm4::gtk;

#[test]
#[ignore = "needs a display"]
#[allow(deprecated)]
fn gui_probe_theme_colours() {
    adw::init().expect("display");
    let ctx = gtk::Label::new(None).style_context();

    for (name, scheme) in [("light", adw::ColorScheme::ForceLight), ("dark", adw::ColorScheme::ForceDark)] {
        adw::StyleManager::default().set_color_scheme(scheme);
        let at = |n: &str| ctx.lookup_color(n).map(|c| c.to_string()).unwrap_or_default();
        println!("PROBE {name}: view_bg={} view_fg={} accent={} borders={}", at("view_bg_color"), at("view_fg_color"), at("accent_color"), at("borders"));
    }
}
