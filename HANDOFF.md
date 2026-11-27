# Handoff: continue Crisol on another machine

## Clone

```bash
git clone https://github.com/jigonzalez930209/crisol
cd crisol
```

## Current state

- Version: **0.1.3** in every crate and package.
- `main` is the active branch; tag `crisol-v0.1.3` marks the rename release.
- The old `egui-workbench` 1.3.0 repository is archived:
  https://github.com/jigonzalez930209/egui-workbench
- The rename is behavior-preserving. The core split has not started yet; it is the next
  phase in [`ROADMAP_CORE.md`](ROADMAP_CORE.md).
- Registries are **not** published yet. `release.yml` is manual and the publish jobs are
  tag-gated; the tokens still need to be configured.
- The GitHub Pages docs site is configured in the repository but has not been deployed
  from this machine.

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

Open [`ROADMAP_CORE.md`](ROADMAP_CORE.md) and start phase 1:

1. Create `crates/crisol-core` with the egui-free guard.
2. Move `src/data/**`, metrics, localization, theme tokens, and atomic storage.
3. Re-export from `crisol` and run the suite.
4. `cargo publish --dry-run -p crisol-core`.
5. Publish `crisol-core 0.1.3` once the registry token is ready.

## Remotes

```text
origin  https://github.com/jigonzalez930209/crisol.git
```

The old remote is archived and should not receive new work.
