#!/usr/bin/env bash
# Build the crisol-circuit WebAssembly demo into docs-site/public/demo/circuit/.
set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
OUT="$ROOT/docs-site/public/demo/circuit"

rustup target add wasm32-unknown-unknown >/dev/null

mkdir -p "$OUT"
cd "$HERE"
wasm-pack build --target web --release \
  --out-dir "$OUT/pkg" \
  --out-name crisol_circuit_web

cp "$HERE/index.html" "$OUT/index.html"
rm -f "$OUT/pkg/.gitignore"
