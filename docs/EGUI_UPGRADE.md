# egui upgrade policy

egui releases roughly every three months and breaks its API. egui types appear in this
crate's public API, so an egui release is a release of `crisol` too. This is the policy
we follow on the 1.x line.

## On the 1.x line

- `crisol` names one egui minor in `Cargo.toml` (`egui = "0.38"`). A patch release may
  move to a later patch of the same egui minor.
- A new egui minor ships as its own `1.x` release with a **Migration** section. It does
  not share a release with an unrelated feature that changes the workbench API.
- The egui-free core (`crisol-core`) and the protocol/schema version independently; an
  egui upgrade does not change them.
- The upgrade release runs the full desktop matrix, the MSRV job, the benchmark baseline,
  `cargo xtask core-check`, and `cargo xtask check`. A regression in the CPU or GPU path
  blocks it.
- `cargo xtask pixels` and `cargo xtask egui-compare <previous release>` run on the
  reference Linux machine. A pixel change is reviewed like an API change; font or
  anti-aliasing noise is called out separately. `cargo xtask snapshots` rewrites the
  references, so run it only after that review.

## Checklist for an upgrade

1. Read egui's changelog and migration notes; list every type that reaches our public
   API.
2. Bump `egui`, `eframe`, `egui_kittest`, and the web crate in the same change; run
   `cargo update -p egui` and commit `Cargo.lock`. `cargo xtask check` does not build the
   projects outside the workspace, so build them too: `crates/crisol-platform-probe` (with
   `--features "wgpu headless"`), `crates/crisol-circuit/web`, `crates/crisol-wasm`, `web`
   and `fuzz`.
3. `cargo xtask check`, `cargo test --workspace --all-features`, and the three-desktop
   matrix.
4. Run the IME and HiDPI pass in [`PLATFORMS.md`](PLATFORMS.md) on the platforms whose
   input or window code changed.
5. Run `cargo xtask egui-compare <revision with the previous egui>`. It draws the docs
   scenes with both versions at 1× and 2× and times their frames, and it fails when a pixel
   changes or a frame gets over 10 % slower in two measurements. Read
   `target/egui-compare/report.html`, and explain in the changelog every change you accept.
   It uses the software renderer on Linux; for Windows and macOS run the *Platform pixels*
   workflow.
6. Add the changelog entry with the egui versions before and after and a Migration
   section for every changed signature.
7. Tag the release. The release workflow publishes it and creates the GitHub release.
