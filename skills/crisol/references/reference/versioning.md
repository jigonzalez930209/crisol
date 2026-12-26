# Versioning and support

> SemVer for every crate and package, the egui and MSRV policies, and the independent protocol, spec, and extension versions. Live page: <https://jigonzalez930209.github.io/crisol/reference/versioning.html>

Every published crate and package follows Semantic Versioning. `1.0.0` was the first
stable promise; the current line is `1.20.0` with no major planned. The chemistry plugins
`crisol-chem-core` and `crisol-mol3d` publish `1.2.0` and `crisol-chem2d` `1.3.0`; the split crates (`crisol-plot-core`, `crisol-ui-kit`, `crisol-plot`,
`crisol-viewer`) publish from the `v1.20.0` tag. `crisol-chem-model` follows the UI line.

| Surface | Version | Compatibility |
|---|---|---|
| Crates and packages | `1.x` | Major/minor/patch per SemVer |
| Host spec | `1` | Newer spec is rejected |
| Host protocol | `1` | Newer protocol is rejected |
| Extension ABI | `0.15` | Manifest declares the supported range |
| Python wheel | abi3 3.9+ | Stable across CPython 3.x |
| npm package | ESM | Types generated from the schema |

## egui and Rust

1.20.0 supports egui/eframe 0.37 and one following egui minor; the next release moves to
0.38. egui patch releases are not pinned. The MSRV is Rust 1.95, checked before each tag by `cargo xtask check`; raising it
requires a minor release and a changelog note.

The UI line and the core version independently: `crisol 1.20.0` uses
`crisol-core 1.7.0`. The chemistry crates keep their own versions; `crisol-chem-model` is part of
the UI line. Host, extensions, and agent are headless by default; remote and fuzz do not link
egui.

## Release flow

A `vX.Y.Z` tag runs one cached workflow: basic tests on one OS, docs, npm, crates, Linux
x86_64/aarch64 wheels, macOS universal2, Windows amd64, PyPI, npm, and the GitHub
release. Nothing is published until every package is built. The crates job publishes the UI line, extension SDK, and chemistry patches;
core and chemistry still accept their own tags. Strict checks run locally before the
tag. CI runs a GPU-free headless lane on every push and a UI lane with snapshots only when
a UI path changed.

See `VERSIONING.md` and `SUPPORT.md` in the repository for the full policy.
