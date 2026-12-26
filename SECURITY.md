# Security

## Reporting

Report vulnerabilities privately through GitHub Security Advisories on
`jigonzalez930209/crisol`. Do not open a public issue for a vulnerability.

Include the affected crate/package and version, a minimal reproduction, and the impact.
We aim to acknowledge within five working days.

## Supported versions

The current UI line is `crisol 1.21.0`, with `crisol-core 1.7.0`, `crisol-extension-sdk
1.12.0`, `crisol-chem2d` `1.4.0`, `crisol-mol3d` `1.3.0`, and `crisol-chem-core` `1.2.0`.
Security fixes land on the latest 1.x line; the archived `legacy package 1.3.0` package
receives no changes. The complete remediation record for the 2026 audit is
`SECURITY_AUDIT.md` (section 10).

## Scope

- `crisol`, `crisol-host`, Python wheels, npm package, C ABI, remote server, agent MCP
  server, and extensions.
- The extension sandbox: no WASI, no ambient filesystem or network, capability-checked
  imports, mandatory `alloc`, and fuel/memory/stack limits.
- The agent permission model: read-only default, frozen command declarations,
  allow-lists, one-use confirmation tokens, patch-path restrictions, and activity log.
- File parsers: CSV, workbook/ZIP, Arrow/Parquet, SQLite, spec, and manifest readers, and
  the chemistry readers (molfile and SDF, SMILES, CDXML, XYZ, PDB, mmCIF, CIF, POSCAR,
  cube).
- Graphics and exports: PlotSpec, PNG/PDF/SVG, GeoJSON tiles, GPU buffers, and viewer
  caches.

## Practices

- `cargo audit` covers the root, wasm, and web lockfiles in CI; `cargo deny check` runs
  with `all-features = true`. Dependencies are reviewed for advisories and licences.
- `cargo xtask check` runs fmt, docs, examples, the C ABI smoke test, `cargo deny`,
  semver checks, and the Rust 1.95 check before a tag.
- GitHub Actions are pinned to full commit SHAs, and workflow inputs pass through quoted
  environment variables.
- Spec, protocol, extension ABI, and package versions are checked and rejected when
  unsupported.
- Extension checksums and signatures are verified against the bytes that are loaded. A
  configured verifier requires a signature; symlinks that escape the extension directory
  are rejected.
- The remote server binds `127.0.0.1` by default. A non-loopback bind requires a bearer
  token (`--token` or `CRISOL_REMOTE_TOKEN`); handshakes validate the upgrade, `Host`,
  version, duplicate headers, and `Origin`. TLS remains the deployer's responsibility.
- The SQLite connector is read-only with a five-second query deadline; connectors and the
  viewer cap what they read into memory (512 MiB per file, 5,000,000 SQLite rows, 5,000,000
  workbook cells). Workbook ZIP members are checked for expansion before inflation.
- Query, `When`, JSON-pointer, math-text, and chemistry parsers bound their recursion and
  allocation. Session files use owner-only permissions and atomic writes.
- MCP is stdio-only and opens no socket. Destructive commands require a single-use token
  bound to the command id; prefer `CRISOL_CONFIRM_FILE` over the environment fallback.

## Known limitations

- The remote server ships authentication but not TLS. Terminate TLS in front of it before
  exposing it beyond a trusted network.
- `ExtensionManager` does not ship a signature algorithm. The application chooses the
  scheme and key and supplies the verifier; a verifier makes signatures mandatory.
- The model-facing agent can propose harmful patches; approvals remain the application's
  control. See `docs-site/reference/agent-threat-model.md`.
- Screen-reader walkthroughs are manual and recorded in
  `docs-site/reference/accessibility-report.md`.
