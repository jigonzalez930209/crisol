# spec: PLAT-08
#!/usr/bin/env bash
set -euo pipefail
BUILD="$(mktemp -d)"
trap 'rm -rf "$BUILD"' EXIT
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"/\1/p' "$ROOT/crates/crisol-c/Cargo.toml" | head -n 1)"
cargo build -p crisol-c
cc "$ROOT/crates/crisol-c/tests/c_abi.c" \
  -I "$ROOT/crates/crisol-c/include" \
  -DCRISOL_VERSION="\"$VERSION\"" \
  -L "$ROOT/target/debug" -lcrisol_c \
  -Wl,-rpath,"$ROOT/target/debug" \
  -o "$BUILD/crisol-c-abi"
"$BUILD/crisol-c-abi"
