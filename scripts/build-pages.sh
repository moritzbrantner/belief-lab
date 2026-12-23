#!/usr/bin/env bash
# Builds the complete site into web/out, for GitHub Pages and for `cargo run -- workbench`.
set -euo pipefail
cd "$(dirname "$0")/.."
scripts/build-wasm.sh
cd web
bun install --frozen-lockfile
bun run build
