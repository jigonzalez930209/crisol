# Versioning and support

## Crates and packages

Every published crate and package follows Semantic Versioning:

- `crisol`, `crisol-host`, `crisol-agent`, `crisol-remote`,
  `crisol-extensions`, `crisol-plot-core`, `crisol-ui-kit`, `crisol-plot`,
  `crisol-viewer`, the chemistry plugins (`crisol-chem-core`, `crisol-chem2d`, and
  `crisol-mol3d`), and the Python and npm packages start the Crisol line at `0.1.3`.
- `crisol-core` starts at `0.1.3` when it is extracted and reaches `1.0.0` on its own
  schedule. The UI (`crisol`) also reaches `1.0.0`; the milestone the old roadmap called
  **2.0** is **Crisol 1.0**.
- After the first publication, core and UI version independently. `crisol 1.2.0` uses
  `crisol-core 1.0.0`; the chemistry plugins remain on their `1.0.0` line. A companion
  crate can publish a minor when it adopts a new feature set without forcing a core
  release. The compatibility table lives in each release's README.
- A major version changes when a public Rust API, the host spec, the protocol, the
  extension ABI, or the C ABI breaks incompatibly.
- A minor version adds compatible API or features.
- A patch version fixes behavior without adding API.

The `0.x` series may break between minors and says so in each changelog. From `1.0`, the
guarantee above applies.

The old `egui-workbench` line is frozen at `1.3.0` and archived. Its history, releases,
and changelog remain available for reference.

## egui policy

The egui policy applies to the UI crate, `crisol`, not to `crisol-core`:

- `crisol` supports egui/eframe `0.37` and one following egui minor after its release,
  through a compatible patch or minor.
- We do not pin egui patch releases; applications may choose any compatible `0.37.x`
  patch.
- An egui API break that cannot be absorbed compatibly requires a new `crisol` minor.
- `crisol-core` does not depend on egui, epaint, emath, or ecolor. An egui upgrade cannot
  break the core.

## Rust version

The minimum supported Rust version is `1.95`, stated in `rust-version` and checked before
each tag by `cargo xtask check` and `cargo xtask core-check`. The policy is the current
stable toolchain and `1.95` for the `0.x` line; raising it requires a minor release and a
changelog note.

## Protocol, spec, and extension interface

These are versioned separately from the crate:

| Surface | Version | Rule |
|---|---|---|
| Host spec | `1` | A host rejects a newer spec with an error. |
| Host protocol | `1` | A host rejects a newer protocol version. |
| Extension ABI | `0.15` | A manifest names its supported range in `api`. |
| C ABI | `0.1.3` | Header `crisol.h`; symbols use the `crisol_*` prefix. |
| Python wheel | abi3 CPython 3.9+ | ABI stable across 3.x. |
| npm package | ESM | TypeScript declarations generated from the spec schema. |

A protocol or spec change that cannot be understood by an older host requires a major
surface version; the crate major can stay unchanged when both versions are carried.

The C ABI was renamed from the old `wb_*` prefix to `crisol_*` in `0.1.3`. This is a
breaking change in the new `0.1.x` line, not a change to the archived
`egui-workbench` 1.3.0.

## Releases

Crisol uses one tag per published crate or package:

- Core: `crisol-core-vX.Y.Z`
- UI: `crisol-vX.Y.Z`
- Bindings: `crisol-python-vX.Y.Z`, `crisol-wasm-vX.Y.Z`, and so on.

Publishing is disabled until the registry tokens are configured. The current
`release.yml` is a manual `workflow_dispatch` smoke test; it does not publish on a push.
When publishing is enabled, the core goes first, then its dependents, waiting for the
crates.io index between versions.

Strict checks run locally before a tag. The manual CI workflow is a one-OS smoke test.

## Support window

Until `1.0`, the latest `0.x` minor receives fixes. From `1.0`, the latest minor receives
fixes. Security fixes are reported through GitHub Security Advisories; see `SECURITY.md`.
