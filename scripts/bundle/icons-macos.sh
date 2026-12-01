#!/usr/bin/env bash
# Generates assets/generated/macos/AppIcon.icns from the master SVG.

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

need iconutil "ships with macOS"

out="$GENERATED/macos"
iconset="$out/AppIcon.iconset"

rm -rf "$iconset"
mkdir -p "$iconset"

# The sizes iconutil expects: each point size at 1x and 2x.
for pt in 16 32 128 256 512; do
  "$(dirname "${BASH_SOURCE[0]}")/render.sh" "$pt" "$iconset/icon_${pt}x${pt}.png"
  "$(dirname "${BASH_SOURCE[0]}")/render.sh" "$((pt * 2))" "$iconset/icon_${pt}x${pt}@2x.png"
done

iconutil -c icns "$iconset" -o "$out/AppIcon.icns"
echo "icons: $out/AppIcon.icns"
