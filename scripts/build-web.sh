#!/usr/bin/env bash
# Builds the browser version of the game into target/pages.
# Needs the wasm32-unknown-unknown target, the wasm-bindgen-cli version that Cargo.lock names, and wasm-opt (binaryen).
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/pages
rm -rf "$out"
mkdir -p "$out"
cargo build --locked --profile web -p squaregg --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir "$out/pkg" target/wasm32-unknown-unknown/web/squaregg.wasm
wasm-opt -Oz -o "$out/pkg/squaregg_bg.wasm" "$out/pkg/squaregg_bg.wasm"
cp -r crates/squaregg_core/assets "$out/assets"

# The bots, which the game starts as programs of their own. Ours is built for speed instead of size.
cp -r web/bots "$out/bots"
bot=$out/bots/squaregg-bot
RUSTFLAGS="-C target-feature=+simd128" cargo build --locked --profile web -p squaregg_bot --lib --target wasm32-unknown-unknown
wasm-bindgen --target web --no-typescript --out-dir "$bot" target/wasm32-unknown-unknown/web/squaregg_bot.wasm
wasm-opt -O3 -o "$bot/squaregg_bot_bg.wasm" "$bot/squaregg_bot_bg.wasm"

cp web/icon.png web/manifest.webmanifest web/resolution.js web/p2p.js web/trystero-*.js "$out/"
# for search engines, language models and the previews of links
cp web/preview.png web/robots.txt web/sitemap.xml web/llms.txt web/google*.html "$out/"
# last, as host.sh takes it to mean that the build is complete
cp web/index.html "$out/"
echo "Built $out (serve it: python3 -m http.server 8080 -d $out)"
