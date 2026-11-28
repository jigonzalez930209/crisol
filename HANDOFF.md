# Handoff: continue Crisol on another machine

## Clone

```bash
git clone https://github.com/jigonzalez930209/crisol
cd crisol
```

## Current state

- Version: **0.1.3**, published on 2026-11-27 from tag `v0.1.3`: the 8 crates on
  crates.io, `crisol-workbench` on PyPI, `crisol` on npm, the GitHub Release, and the docs
  at https://jigonzalez930209.github.io/crisol/.
- The secrets `CARGO_REGISTRY_TOKEN`, `PYPI_API_TOKEN` and `NPM_TOKEN` are set. Pushing a
  `v*` tag publishes everything; rehearse first with `gh workflow run release.yml --ref main`.
- The old `egui-workbench` 1.3.0 repository is archived:
  https://github.com/jigonzalez930209/egui-workbench
- `crisol-core 0.1.3` exists at `crates/crisol-core` and the UI depends on it. The plan
  is [`ROADMAP_CORE.md`](ROADMAP_CORE.md); the requirements and the tests that prove them
  are [`docs/CORE_SPEC.md`](docs/CORE_SPEC.md), and the implementation rules are in
  [`docs/CORE.md`](docs/CORE.md). Phase 1 (data, theme, metrics, locale, atomic storage)
  is extracted; run `cargo xtask core-check` and `cargo xtask spec-check`.

## Toolchain

- Rust `1.97.1` from `rust-toolchain.toml`; MSRV `1.95`.
- Node `22+` for `docs-site` and the wasm package.
- Linux packages used by CI: `libxkbcommon-dev libwayland-dev libx11-dev libxi-dev
  libxcursor-dev libxrandr-dev libgl1-mesa-dev mesa-vulkan-drivers libvulkan1 xvfb`.

## First commands

```bash
cargo xtask check
cargo test --workspace --lib
cargo clippy --workspace --all-targets -- -D warnings
cd docs-site && npm ci && npm run build
```

`cargo xtask check` needs `cargo-deny`, `cargo-semver-checks`, `wasm-pack`, `chromedriver`
and the `1.95` toolchain for the full matrix. Without them it skips those steps, as it did
on the machine that ran the migration.

## Next step

The core plan is complete through `crisol-core 1.0.0`. The next work is the UI 1.0
adoption (phase 7): remove duplicate types/deprecations and publish `crisol 1.0.0`.
All core gates are green, including branch coverage, `miri`, the Go client,
`cargo-semver-checks`, the crates.io publication, and the fresh-project install.

The phase 1 commands are already wired:

```bash
cargo xtask baseline            # freeze the test, snapshot, tree, wasm, and bench baseline
cargo xtask baseline --compare
cargo xtask golden --verify
cargo xtask core-check
cargo xtask spec-check
cargo xtask pixels              # reference container, 1x + 2x
cargo xtask doctor
cargo xtask wasm --size-report
```

If `cargo` says a locked version does not exist, the local index is stale: remove
`~/.cargo/registry/index` and retry.

## Remotes

```text
origin  https://github.com/jigonzalez930209/crisol.git
```

The old remote is archived and should not receive new work.
