//! Guards against icon names that the theme does not ship.

use super::*;
use std::collections::HashSet;
use std::path::PathBuf;

/// Directories that may hold the Adwaita icon theme.
fn data_dirs() -> Vec<PathBuf> {
    let var = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = var.split(':').filter(|d| !d.is_empty()).map(PathBuf::from).collect();
    dirs.push("/usr/share".into());
    dirs.push("/usr/local/share".into());
    // NOTE: Homebrew and MacPorts; absent from the default XDG_DATA_DIRS on macOS.
    dirs.push("/opt/homebrew/share".into());
    dirs.push("/opt/local/share".into());
    dirs
}

/// Finds `<name>.svg` under the symbolic section of the Adwaita theme.
fn resolves(name: &str) -> Option<bool> {
    let roots: Vec<PathBuf> = data_dirs().into_iter().map(|d| d.join("icons/Adwaita/symbolic")).filter(|d| d.is_dir()).collect();
    if roots.is_empty() {
        // NOTE: no theme installed (minimal CI image), nothing to compare to.
        return None;
    }

    let found = roots.iter().any(|root| {
        std::fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .any(|ctx| ctx.path().join(format!("{name}.svg")).is_file())
    });
    Some(found)
}

#[test]
fn names_are_unique_and_symbolic() {
    let mut seen = HashSet::new();
    for name in ALL {
        assert!(name.ends_with("-symbolic"), "{name} is not symbolic");
        assert!(seen.insert(*name), "{name} is declared twice");
    }
}

#[test]
fn every_icon_resolves_in_adwaita() {
    let missing: Vec<&str> = ALL.iter().copied().filter(|n| resolves(n) == Some(false)).collect();
    assert!(missing.is_empty(), "icons missing from Adwaita: {missing:?}");
}
