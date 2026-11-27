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
- The core split has not started. The plan is [`ROADMAP_CORE.md`](ROADMAP_CORE.md); the
  requirements and the tests that prove them are [`docs/CORE_SPEC.md`](docs/CORE_SPEC.md).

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

Phase 1 of [`ROADMAP_CORE.md`](ROADMAP_CORE.md), in this order:

1. Freeze the baseline and the golden fixtures from the published 0.1.3
   (`xtask baseline`, `xtask golden`), and make every snapshot bit-exact on the lavapipe
   reference (`docs/CORE_SPEC.md` §5).
2. Create `crates/crisol-core` with the egui-free guard and `xtask core-check`.
3. Move `src/data/**`, metrics, localization, theme tokens, and atomic storage behind
   `legacy-*` parity features.
4. Re-export from `crisol::core`; `baseline --compare` shows no pixel change.
5. Publish `crisol-core 0.1.3`.

If `cargo` says a locked version does not exist, the local index is stale: remove
`~/.cargo/registry/index` and retry.

## Remotes

```text
origin  https://github.com/jigonzalez930209/crisol.git
```

The old remote is archived and should not receive new work.
