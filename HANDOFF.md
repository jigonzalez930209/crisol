# Handoff: continue Crisol on another machine

## Clone

```bash
git clone https://github.com/jigonzalez930209/crisol
cd crisol
```

## Current state

- Version: **1.2.0** on the UI line, published from tag `v1.2.0`: `crisol`, host,
  extensions, agent, and remote on crates.io; `crisol-workbench` on PyPI; `crisol` on npm;
  the GitHub Release; and the docs at https://jigonzalez930209.github.io/crisol/.
- `crisol-core 1.0.0` and the chemistry plugins remain on `1.0.0` and are published from
  their own tags. The UI depends on the core with an exact pin.
- The secrets `CARGO_REGISTRY_TOKEN`, `PYPI_API_TOKEN` and `NPM_TOKEN` are set. Pushing a
  `v*` tag publishes everything; rehearse first with `gh workflow run release.yml --ref main`.
- The old `egui-workbench` 1.3.0 repository is archived:
  https://github.com/jigonzalez930209/egui-workbench
- `crisol-core 1.0.0` lives at `crates/crisol-core`; the UI re-exports it. The plan is
  [`ROADMAP_CORE.md`](ROADMAP_CORE.md); the requirements and tests are
  [`docs/CORE_SPEC.md`](docs/CORE_SPEC.md), and the boundary rules are in
  [`docs/CORE.md`](docs/CORE.md). Run `cargo xtask core-check`, `cargo xtask egui-check`,
  and `cargo xtask spec-check`.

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

Crisol 1.2.0 is published on the UI line. `crisol-host` and `crisol-extensions` are
headless by default; the agent keeps `ui` for `Automation::replay` and is headless with
`default-features = false`; remote and fuzz are headless. Future work starts from
`crisol-core 1.0.0` and `crisol 1.2.0`. All gates are green, including branch coverage,
`miri`, the Go client, `cargo-semver-checks`, the crates.io publications, and the
fresh-project installs.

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
