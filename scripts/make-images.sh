#!/usr/bin/env bash
# Makes the images that the game and its page ship from the original drawings in art. Only needed when those change.
# Needs ImageMagick 7, pngquant, oxipng, Chrome and the font Fira Mono.
set -euo pipefail
cd "$(dirname "$0")/.."
to=crates/squaregg_core/assets

# The main menu shows her as high as the window. 1600 pixels are sharp on most screens, and 256 colours are
# enough for this drawing. Together that's a fifth of the download and 30% less graphics memory.
magick art/squaregg-chan.png -resize x1600 -strip png32:- | pngquant --speed 1 256 - > "$to/squaregg-chan.png"

# The skins are made from the colours of the egg, so it keeps every pixel as it is.
cp art/egg.png "$to/egg.png"

oxipng --opt max --strip all "$to/squaregg-chan.png" "$to/egg.png"

# The picture that a shared link shows. Chrome draws it, as it's good at text.
preview=$(mktemp --suffix=.png)
trap 'rm -f "$preview"' EXIT
google-chrome --headless --hide-scrollbars --force-device-scale-factor=1 --allow-file-access-from-files \
  --virtual-time-budget=5000 --window-size=1200,630 --screenshot="$preview" "file://$PWD/art/preview.html"
pngquant --speed 1 256 - < "$preview" > web/preview.png
oxipng --opt max --strip all web/preview.png
