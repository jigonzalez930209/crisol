# Versioning and support

Every published crate and package follows [Semantic Versioning](https://semver.org/).
Crisol is on the **1.x** line; no major release is planned.

## Current versions

| Surface | Version | Notes |
|---|---|---|
| `crisol` and the UI line | `1.20.0` | `crisol-host`, `crisol-python`, `crisol-remote`, `crisol-agent`, `crisol-extensions`, `crisol-c`, `crisol-plot-core`, `crisol-ui-kit`, `crisol-plot`, `crisol-plot-render`, `crisol-viewer`, `crisol-geo`, `crisol-chem-model`, `crisol-window`, `crisol-dialogs` |
| `crisol-core` | `1.7.0` | Independent version; the UI uses an exact pin |
| Chemistry | `1.3.0` | `crisol-chem2d`; `crisol-chem-core` and `crisol-mol3d` are on `1.2.0`, `crisol-sciform` on `1.0.1` |
| Circuit editor | `1.1.1` | `crisol-circuit`; independent line |
| `crisol-extension-sdk` | `1.12.0` | Guest crate; independent patch line |
| Host spec | `1` | A newer spec is rejected |
| Host protocol | `1` | A newer protocol is rejected |
| Extension ABI | `0.15` | A manifest declares its supported range |
| Python wheel | abi3 3.9+ | `pip install crisol-workbench` |
| npm package | ESM | `npm install crisol` |

`crisol-core` advances when its API changes; 1.4.0 carries the security validation
changes. The UI line advances when a track closes;
closes; patches stay inside a track. A track that cannot close leaves the previous
version published; it never skips a minor or opens a major.

## Compatibility

- New behavior lands in a minor; compatible fixes land in a patch.
- The public paths of `crisol` keep working through re-exports. The current split is
  `crisol-plot-core`, `crisol-ui-kit`, `crisol-plot`, `crisol-plot-render`,
  `crisol-viewer`, `crisol-geo`, and `crisol-chem-model`.
- `HostSpec` and the host protocol reject a newer version with an error rather than
  guessing.
- The extension ABI is versioned separately; the optional Component Model uses the
  `crisol:extension` WIT world.
- The core and the UI version independently: `crisol 1.20.0` uses `crisol-core 1.7.0`.
- The original pre-rename package line is frozen at `1.3.0` and archived. It is not a
  compatibility target.

## egui and Rust

`crisol 1.20.0` targets egui/eframe `0.37` and one following egui minor; the next release
moves to `0.38`. egui patch releases are not pinned. The MSRV is Rust `1.95`, checked before a tag by
`cargo xtask check` and `cargo xtask core-check`. Raising it requires a minor release and
a changelog note. A new egui minor is its own release with a Migration section.

## Release flow

A `vX.Y.Z` tag runs one cached workflow: the version/changelog gate, tests, the reusable
Docs workflow, npm, crates, Linux x86_64/aarch64 wheels, macOS universal2, Windows amd64,
PyPI, npm, and the GitHub release. Nothing is published until every package is built.
The crates job publishes the UI line, extension SDK,
and chemistry patches; `crisol-core` and chemistry still accept their own
`crisol-core-v*` tags. Strict checks run locally before the tag.

The Docs workflow can also be dispatched alone with `gh workflow run docs.yml`. It builds
the wasm demo, records the performance dashboard, builds VitePress, and deploys Pages;
the Release workflow calls the same file on a tag.

## C ABI

The C ABI ships as a GitHub release archive (`crisol-c-<platform>.zip`) and is
`publish = false` on crates.io. The header is `crates/crisol-c/include/crisol.h`; symbols
use the `crisol_*` prefix and the ABI becomes stable with the 1.x line.

## Support

- Platforms: Linux X11/Wayland, macOS, Windows, and the WebAssembly host.
- Rust: 1.95 MSRV and current stable.
- Python: CPython 3.9+ with abi3 wheels.
- Data: CSV, workbook, Arrow, Parquet, SQLite, Polars, HDF5, NetCDF, Zarr, and the
  Python bindings.
- Accessibility: automated contrast and spec audits are green; the manual screen-reader
  checklist is in `docs-site/reference/accessibility-report.md`.
