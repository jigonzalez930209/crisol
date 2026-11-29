#!/usr/bin/env bash
# Compile-check every complete Rust example marked with <!-- compile --> in the docs.
# Blocks marked with <!-- run --> are also executed; each one must exit successfully.
#
# Each marked block becomes a binary in a temporary crate that depends on every public
# crate in this repository. Short snippets are intentionally not marked; they are not
# standalone programs.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SITE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/crisol-docs.XXXXXX")"
trap 'rm -rf "$WORK"' EXIT

python3 - "$SITE" "$WORK" <<'PY'
import re
import sys
from pathlib import Path

site = Path(sys.argv[1])
work = Path(sys.argv[2])
out = work / "src" / "bin"
out.mkdir(parents=True)

pattern = re.compile(
    r"<!--\s*(compile|run)\s*-->\s*\n```rust[^\n]*\n(.*?)\n```",
    re.DOTALL,
)

count = 0
runnable: list[str] = []
# The agent skill's SKILL.md carries its own program; its references are copies of these pages.
skill_pages = sorted((site.parent / "skills").glob("*/SKILL.md"))
for page in sorted(site.rglob("*.md")) + skill_pages:
    if "node_modules" in page.parts or ".vitepress" in page.parts:
        continue
    text = page.read_text(encoding="utf-8")
    for index, match in enumerate(pattern.finditer(text), start=1):
        count += 1
        kind, source = match.group(1), match.group(2)
        stem = page.parent.name if page.name == "SKILL.md" else page.stem
        name = re.sub(r"[^a-z0-9]+", "_", stem.lower()).strip("_")
        path = out / f"{name}_{index}.rs"
        path.write_text(source + "\n", encoding="utf-8")
        if kind == "run":
            runnable.append(f"{name}_{index}")
        print(f"  {path.name} <- {page.relative_to(site.parent)} ({kind})")

if count == 0:
    raise SystemExit("no <!-- compile --> or <!-- run --> blocks found")
print(f"extracted {count} example(s); {len(runnable)} runnable")
(work / "runnable.txt").write_text("\n".join(runnable) + "\n", encoding="utf-8")
PY

{
  printf '[package]\nname = "crisol-docs-examples"\nversion = "0.0.0"\nedition = "2024"\npublish = false\n\n'
  printf '[workspace]\n\n'
  printf '[dependencies]\n'
  printf 'crisol = { path = "%s", features = ["geo"] }\n' "$ROOT"
  printf 'crisol-core = { path = "%s/crates/crisol-core", features = ["serde", "data", "storage", "state", "threads", "arrow", "parquet", "sqlite", "polars", "hdf5", "netcdf", "zarr", "spec", "protocol", "extensions", "agent"] }\n' "$ROOT"
  printf 'crisol-plot-core = { path = "%s/crates/crisol-plot-core", features = ["serde"] }\n' "$ROOT"
  printf 'crisol-plot-render = { path = "%s/crates/crisol-plot-render" }\n' "$ROOT"
  printf 'crisol-ui-kit = { path = "%s/crates/crisol-ui-kit", features = ["serde"] }\n' "$ROOT"
  printf 'crisol-geo = { path = "%s/crates/crisol-geo", features = ["geojson"] }\n' "$ROOT"
  printf 'crisol-extensions = { path = "%s/crates/crisol-extensions", features = ["component"] }\n' "$ROOT"
  printf 'crisol-chem-core = { path = "%s/crates/crisol-chem-core" }\n' "$ROOT"
  printf 'crisol-chem-model = { path = "%s/crates/crisol-chem-model" }\n' "$ROOT"
  printf 'crisol-headless = { path = "%s/crates/crisol-headless" }\n' "$ROOT"
  printf 'crisol-extension-sdk = { path = "%s/crates/crisol-extension-sdk" }\n' "$ROOT"
  printf 'serde_json = "1"\n'
  printf 'polars-core = { version = "0.55", default-features = false }\n'
} > "$WORK/Cargo.toml"

cd "$WORK"
CARGO_TARGET_DIR="$ROOT/target/docs-examples" cargo check --bins
printf 'doc examples compile\n'
if [ -s runnable.txt ]; then
  while IFS= read -r example; do
    [ -n "$example" ] || continue
    echo "run $example"
    CARGO_TARGET_DIR="$ROOT/target/docs-examples" cargo run --quiet --bin "$example"
  done < runnable.txt
fi
printf 'doc examples run\n'
