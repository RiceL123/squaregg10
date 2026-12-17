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
cp web/icon.png web/manifest.webmanifest web/resolution.js web/p2p.js web/trystero-*.js "$out/"
# last, as host.sh takes it to mean that the build is complete
cp web/index.html "$out/"
echo "Built $out (serve it: python3 -m http.server 8080 -d $out)"
