#!/usr/bin/env bash
# Shared paths and helpers for the bundler scripts. Source it, don't run it.

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
ASSETS="$ROOT/assets"
GENERATED="$ASSETS/generated"
DIST="$ROOT/dist"

# Master artwork every platform's icons are rendered from.
SOURCE_SVG="$ASSETS/logo.svg"

APP_NAME="Gears"
BIN_NAME="gears"
APP_ID="dev.themosthigh.gear"

# Fraction of the icon canvas the artwork may fill, as a percentage.
# NOTE: macOS icons keep a transparent margin; 80% matches the system grid.
ART_PERCENT=80

# Corner rounding applied to the icon artwork (see render.sh).
CORNER_RATIO=0.2237

die() { echo "error: $*" >&2; exit 1; }

need() { command -v "$1" >/dev/null 2>&1 || die "'$1' not found (${2:-install it and retry})"; }

# Package version from Cargo.toml, so bundles and the crate never disagree.
crate_version() { sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/Cargo.toml" | head -n1; }
