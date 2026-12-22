#!/bin/sh
# The same seeds must break things the same way natively and in the browser.
set -e
cd "$(dirname "$0")"
native=$(cargo run -q --release --example digest)
cargo build -q --release --example digest --target wasm32-unknown-unknown
wasm=$(node -e '
const m = new WebAssembly.Module(require("fs").readFileSync("target/wasm32-unknown-unknown/release/examples/digest.wasm"));
const e = new WebAssembly.Instance(m, {}).exports;
console.log(BigInt.asUintN(64, e.digest()).toString(16).padStart(16, "0"));')
echo "native $native"
echo "wasm   $wasm"
[ "$native" = "$wasm" ]
