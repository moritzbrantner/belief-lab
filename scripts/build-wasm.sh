#!/usr/bin/env bash
# Builds the Rust pipeline as WebAssembly into web/wasm.
set -euo pipefail
cd "$(dirname "$0")/.."

version="$(sed -n 's/^wasm-bindgen = "=\([0-9.]*\)"$/\1/p' apps/belief-cli/Cargo.toml)"
if [[ "$(wasm-bindgen --version 2>/dev/null)" != "wasm-bindgen $version" ]]; then
  echo "Install the matching binding generator: cargo install wasm-bindgen-cli --version $version --locked" >&2
  exit 1
fi
cargo build --locked --release -p belief-cli --lib --target wasm32-unknown-unknown
rm -rf web/wasm
wasm-bindgen target/wasm32-unknown-unknown/release/belief_cli.wasm --target web --out-dir web/wasm
