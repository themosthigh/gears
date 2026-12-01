#!/usr/bin/env bash
# render.sh <size> <out.png>
# Renders the master SVG centred on a transparent <size> x <size> square.
# The artwork is not square (a stamp), so it is fitted by height and padded.

source "$(dirname "${BASH_SOURCE[0]}")/common.sh"

size="${1:?size}"
out="${2:?output png}"

need rsvg-convert "brew install librsvg"
[ -f "$SOURCE_SVG" ] || die "missing $SOURCE_SVG"

# Intrinsic aspect ratio from the viewBox ("minx miny width height").
read -r vb_w vb_h < <(sed -n 's/.*viewBox="[^ ]* [^ ]* \([0-9.]*\) \([0-9.]*\)".*/\1 \2/p' "$SOURCE_SVG" | head -n1)
[ -n "${vb_w:-}" ] || die "no viewBox in $SOURCE_SVG"

# Fit inside the art box, whichever side is the limiting one.
read -r w h left top < <(awk -v s="$size" -v p="$ART_PERCENT" -v vw="$vb_w" -v vh="$vb_h" 'BEGIN {
  box = s * p / 100
  scale = (box / vw < box / vh) ? box / vw : box / vh
  w = int(vw * scale + 0.5); h = int(vh * scale + 0.5)
  printf "%d %d %d %d\n", w, h, int((s - w) / 2), int((s - h) / 2)
}')

# Corner radius of the macOS icon shape, as a fraction of the artwork's short side.
# NOTE: 0.2237 is Apple's icon grid radius (185 / 824); a plain rounded rect, not a true squircle.
radius=$(awk -v w="$w" -v h="$h" -v r="$CORNER_RATIO" 'BEGIN { m = (w < h) ? w : h; printf "%.2f", m * r }')

# The logo is embedded as a data URI inside a wrapper that clips it to the
# rounded shape, because rsvg-convert has no mask option of its own.
wrapper="$(mktemp -t gears-icon).svg"
trap 'rm -f "$wrapper"' EXIT
b64="$(base64 < "$SOURCE_SVG" | tr -d '\n')"

cat > "$wrapper" <<SVG
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="$size" height="$size" viewBox="0 0 $size $size">
  <defs><clipPath id="shape"><rect x="$left" y="$top" width="$w" height="$h" rx="$radius"/></clipPath></defs>
  <image clip-path="url(#shape)" x="$left" y="$top" width="$w" height="$h" xlink:href="data:image/svg+xml;base64,$b64"/>
</svg>
SVG

mkdir -p "$(dirname "$out")"
rsvg-convert -f png -o "$out" "$wrapper"
