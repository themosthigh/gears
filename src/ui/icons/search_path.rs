//! Makes GTK find the Adwaita icon theme on macOS.
//!
//! WARN: GLib's default `XDG_DATA_DIRS` is `/usr/local/share:/usr/share`, so
//! a Homebrew install (`/opt/homebrew/share/icons/Adwaita`) is never searched
//! and every named icon draws as the "missing image" placeholder. Linux
//! always has the theme on the default path, so this is macOS only.

#[cfg(target_os = "macos")]
use std::path::PathBuf;

/// Icon directories worth adding, most specific first: `$HOMEBREW_PREFIX`,
/// then Apple Silicon and Intel Homebrew defaults, then MacPorts.
#[cfg(target_os = "macos")]
fn candidates() -> Vec<PathBuf> {
    let mut dirs = Vec::new();

    if let Some(prefix) = std::env::var_os("HOMEBREW_PREFIX") {
        dirs.push(PathBuf::from(prefix).join("share/icons"));
    }
    for root in ["/opt/homebrew", "/usr/local", "/opt/local"] {
        dirs.push(PathBuf::from(root).join("share/icons"));
    }

    dirs
}

/// Registers every existing icon directory with the default `IconTheme`.
///
/// NOTE: call after GTK is initialised (`RelmApp::new`) and before any
/// window is built, otherwise widgets resolve their icons too early.
#[cfg(target_os = "macos")]
pub fn register() {
    use relm4::gtk::{IconTheme, gdk};

    let Some(display) = gdk::Display::default() else {
        return;
    };
    let theme = IconTheme::for_display(&display);

    for dir in candidates().into_iter().filter(|d| d.join("Adwaita").is_dir()) {
        theme.add_search_path(dir);
    }
}

/// No-op elsewhere: the theme is already on the default search path.
#[cfg(not(target_os = "macos"))]
pub fn register() {}
