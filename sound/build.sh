#!/bin/bash
# Builds the sound engine for the browser: web/public/assets/audio/sound.wasm
set -e
here="$(cd "$(dirname "$0")" && pwd)"
out="$here/../web/public/assets/audio"
cd "$here"
cargo build --release --lib --target wasm32-unknown-unknown
mkdir -p "$out"
cp target/wasm32-unknown-unknown/release/sound.wasm "$out/sound.wasm"
ls -l "$out/sound.wasm"
