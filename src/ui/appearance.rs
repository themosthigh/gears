//! Applies the saved colour scheme to the whole app through libadwaita's
//! style manager, so the sidebar, list, reader, composer and every web view
//! follow it (the web views repaint on the manager's `dark` change).

use relm4::adw;

use crate::prefs::Appearance;

pub fn scheme(a: Appearance) -> adw::ColorScheme {
    match a {
        Appearance::System => adw::ColorScheme::Default,
        Appearance::Light => adw::ColorScheme::ForceLight,
        Appearance::Dark => adw::ColorScheme::ForceDark,
    }
}

/// Applies `a` now, app-wide.
pub fn apply(a: Appearance) {
    adw::StyleManager::default().set_color_scheme(scheme(a));
}

/// Applies the saved choice; call once libadwaita is initialised and before
/// the first window is shown, so nothing flashes in the wrong scheme.
pub fn apply_saved() {
    apply(crate::prefs::appearance());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_choice_maps_to_its_scheme() {
        assert_eq!(scheme(Appearance::System), adw::ColorScheme::Default);
        assert_eq!(scheme(Appearance::Light), adw::ColorScheme::ForceLight);
        assert_eq!(scheme(Appearance::Dark), adw::ColorScheme::ForceDark);
    }
}
