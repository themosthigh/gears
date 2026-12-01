#!/usr/bin/env bash
# dmg.sh build   -> dist/Gears.app and dist/Gears-<version>.dmg
# dmg.sh install -> copies the app out of the dmg into ~/Applications
#                   (override with INSTALL_DIR=/Applications).

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

here="$(dirname "${BASH_SOURCE[0]}")"
app="$DIST/$APP_NAME.app"
version="$(crate_version)"
dmg="$DIST/$APP_NAME-$version.dmg"

# WARN: a release without credentials would ship a sign-in that cannot work,
# so refuse here instead of falling back to build.rs's empty placeholder.
require_credentials() {
  for f in "${GEARS_CREDENTIALS:-}" "$ROOT/credentials.json" "$ROOT/../../credentials.json"; do
    [ -n "$f" ] && [ -f "$f" ] && return 0
  done
  die "credentials.json not found (set GEARS_CREDENTIALS or place it in the repo root)"
}

build() {
  need hdiutil "ships with macOS"
  require_credentials

  "$here/icons-macos.sh"

  (cd "$ROOT" && cargo build --release)

  rm -rf "$app"
  mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

  cp "$ROOT/target/release/$BIN_NAME" "$app/Contents/MacOS/$BIN_NAME"
  cp "$GENERATED/macos/AppIcon.icns" "$app/Contents/Resources/AppIcon.icns"

  sed -e "s/@APP_NAME@/$APP_NAME/g" -e "s/@APP_ID@/$APP_ID/g" \
      -e "s/@BIN_NAME@/$BIN_NAME/g" -e "s/@VERSION@/$version/g" \
      "$here/Info.plist.in" > "$app/Contents/Info.plist"

  # NOTE: GTK4/libadwaita come from Homebrew. dylibbundler copies them into
  # the bundle so the app runs on machines without Homebrew.
  if command -v dylibbundler >/dev/null 2>&1; then
    dylibbundler -od -b -x "$app/Contents/MacOS/$BIN_NAME" \
      -d "$app/Contents/Frameworks" -p "@executable_path/../Frameworks" >/dev/null
  else
    echo "warning: dylibbundler not found; the app still needs Homebrew's GTK4 libraries (brew install dylibbundler)" >&2
  fi

  rm -f "$dmg"
  hdiutil create -quiet -volname "$APP_NAME" -srcfolder "$app" -ov -format UDZO "$dmg"
  echo "dmg: $dmg"
}

install() {
  [ -f "$dmg" ] || die "$dmg not found; run 'make build dmg' first"

  dest="${INSTALL_DIR:-$HOME/Applications}"
  mnt="$(mktemp -d)"
  trap 'hdiutil detach -quiet "$mnt" 2>/dev/null || true; rmdir "$mnt" 2>/dev/null || true' EXIT

  hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mnt" "$dmg"
  mkdir -p "$dest"
  rm -rf "$dest/$APP_NAME.app"
  cp -R "$mnt/$APP_NAME.app" "$dest/"
  echo "installed: $dest/$APP_NAME.app"
}

case "${1:-}" in
  build) build ;;
  install) install ;;
  *) die "usage: dmg.sh build|install" ;;
esac
