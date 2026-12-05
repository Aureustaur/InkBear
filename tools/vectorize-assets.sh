#!/usr/bin/env bash
# Rebuilds assets/inkbear-icon.svg, assets/inkbear-icon.png and assets/inkbear-logo.svg from the
# JPG art next to them.
#
# The art is painterly, so there is no vector original to recover: posterise to a small palette,
# trace one potrace mask per colour, and stack the layers largest-area first so the detail sits on
# top. Two things are pulled out before tracing because they turn into ragged outlines rather than
# texture: palette colours covering under 0.5 percent of the pixels, and the flat mid-tone greys,
# which are painted into the tile background instead.
#
# Needs ImageMagick, potrace and rsvg-convert. Output is deterministic for a given tool version.
set -euo pipefail
cd "$(dirname "$0")/.."

# Palette of an image as "count #hex" lines, largest area first.
palette() {
    magick "$1" -format %c histogram:info:- |
        sed -E 's/^ *([0-9]+):.*#([0-9A-Fa-f]{6}).*/\1 \2/' |
        sort -rn
}

# Succeeds when a hex colour is one of the art's flat mid-tone greys.
is_flat_grey() {
    awk -v hex="$1" 'BEGIN {
        r = strtonum("0x" substr(hex, 1, 2))
        g = strtonum("0x" substr(hex, 3, 2))
        b = strtonum("0x" substr(hex, 5, 2))
        mx = (r > g ? r : g); mx = (mx > b ? mx : b)
        mn = (r < g ? r : g); mn = (mn < b ? mn : b)
        exit !(mx - mn <= 50 && mx >= 80 && mx <= 235)
    }'
}

# usage: vectorize source output colours width [blur] [crop] [background]
# background: when given, flat mid-tone greys are painted into it before tracing.
vectorize() {
    local src=$1 out=$2 colors=$3 width=$4 blur=${5:-} crop=${6:-} background=${7:-}
    local work
    work=$(mktemp -d)
    if [ -n "$crop" ]; then
        magick "$src" -crop "$crop" +repage "$work/c.png"
    else
        cp "$src" "$work/c.png"
    fi
    local args=(-resize "${width}x")
    [ -n "$blur" ] && args+=(-blur "$blur")
    magick "$work/c.png" "${args[@]}" -strip -colors "$colors" -depth 8 -dither None "$work/q.png"

    local hex
    if [ -n "$background" ]; then
        for hex in $(palette "$work/q.png" | awk '{print $2}'); do
            if is_flat_grey "$hex"; then
                magick "$work/q.png" -fill "$background" -opaque "#$hex" "$work/q.png"
                echo "folded $hex into $background" >&2
            fi
        done
    fi

    local w h total rows row count
    w=$(magick identify -format %w "$work/q.png")
    h=$(magick identify -format %h "$work/q.png")
    total=$((w * h))
    mapfile -t rows < <(palette "$work/q.png")
    {
        echo "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 $w $h\" width=\"$w\" height=\"$h\">"
        for row in "${rows[@]}"; do
            [ -n "$row" ] || continue
            count=${row%% *}
            hex=${row##* }
            if [ $((count * 1000 / total)) -lt 5 ]; then
                continue
            fi
            magick "$work/q.png" -transparent "#$hex" -alpha extract -threshold 50% "$work/m.pbm" </dev/null
            potrace "$work/m.pbm" --svg --output "$work/p.svg" \
                --turdsize 400 --alphamax 1.2 --opttolerance 0.3 </dev/null 2>/dev/null
            sed -n '/<g /,/<\/g>/p' "$work/p.svg" | sed "s/#000000/#$hex/g"
        done
        echo "</svg>"
    } >"$out"
    rm -rf "$work"
}

# The icon art sits on a white margin with a soft drop shadow. Cropping to the tile leaves the
# shadow out, so a launcher shows the rounded square edge to edge.
vectorize assets/InkBear-Icon.jpg assets/inkbear-icon.svg 10 640 0x1 1776x1776+136+136 "#1E2837"
vectorize assets/InkBear-logo.jpg assets/inkbear-logo.svg 8 2000

rsvg-convert -w 256 -h 256 assets/inkbear-icon.svg -o assets/inkbear-icon.png
