#!/bin/bash
# Builds the simulation for the browser: web/public/assets/sim.wasm
set -e
cd "$(dirname "$0")/../sim"
# libm's one-instruction roots count as unstable.
RUSTC_BOOTSTRAP=1 RUSTFLAGS="-C target-feature=+simd128" cargo build -q --profile web --lib --target wasm32-unknown-unknown
mkdir -p ../web/public/assets
cp target/wasm32-unknown-unknown/web/sim.wasm ../web/public/assets/sim.wasm
ls -l ../web/public/assets/sim.wasm
