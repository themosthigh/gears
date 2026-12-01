//! Embeds `credentials.json` into the binary so a bundled app needs no
//! side file. The copy lives in `OUT_DIR`, never in the source tree.

use std::path::{Path, PathBuf};
use std::{env, fs};

/// Where the OAuth client file may live, most specific first:
/// `$GEARS_CREDENTIALS`, the package root, then the repo root (a worktree
/// under `.worktrees/<name>` sits two levels below it).
fn candidates(manifest_dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();

    if let Some(p) = env::var_os("GEARS_CREDENTIALS") {
        found.push(PathBuf::from(p));
    }

    found.push(manifest_dir.join("credentials.json"));
    found.push(manifest_dir.join("../../credentials.json"));
    found
}

fn main() {
    println!("cargo:rerun-if-env-changed=GEARS_CREDENTIALS");

    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR")).join("credentials.json");

    let paths = candidates(&manifest_dir);
    for p in &paths {
        println!("cargo:rerun-if-changed={}", p.display());
    }

    match paths.iter().find(|p| p.is_file()) {
        Some(src) => {
            fs::copy(src, &out).expect("copy credentials.json into OUT_DIR");
        }
        None => {
            // WARN: an empty placeholder keeps `cargo check`/`cargo test` working
            // without secrets; sign-in then needs $GEARS_CREDENTIALS at runtime.
            // Release bundles are guarded against this in scripts/bundle.
            println!("cargo:warning=credentials.json not found; building WITHOUT embedded OAuth credentials");
            fs::write(&out, "").expect("write placeholder credentials");
        }
    }
}
