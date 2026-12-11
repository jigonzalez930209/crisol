# Migration guide

> Move an application from the 0.3 shell to the current 1.15 line without changing its public paths. Live page: <https://jigonzalez930209.github.io/crisol/reference/migration.html>

This page is for applications that started on the 0.3 shell and have not taken the 1.x
updates. The presentation API stayed at the same paths; most of the work is choosing the
new state, data, and client layers that fit the application.

## Crate and features

The original package is archived. The current package is `crisol`:

```toml
crisol = "1.17"
```

A minimal build skips the icon packs and the plot stack:

```toml
crisol = { version = "1.17", default-features = false, features = ["lucide-icons", "serde"] }
```

The host, extensions, and agent crates are separate and headless by default:

```toml
crisol-host = { version = "1.17", features = ["full"] }
crisol-extensions = "1.17"
crisol-agent = "1.17"
```

## State and commands

1. Register every action in a `CommandRegistry`; route menus, the palette, and shortcuts
   through it. `When` replaces hand-written enabled checks.
2. Add the undo `History`, `CommandJournal`, and `MacroLibrary` if the application has
   undo or replay.
3. Replace a custom session writer with `Workspace`, `Stash`, `HotExit`, and `Recovery`.
4. Keep `Documents<T>` for tab order; keep file I/O in `App::handle`.

## Data and charts

- Move tables to `Dataset`/`Column` and the safe query language; the CSV, workbook,
  Arrow, Parquet, SQLite, Polars, HDF5, NetCDF, and Zarr connectors share one model.
- Move chart descriptions to `PlotSpec` when the same chart must render on the desktop,
  in Python, and in a headless report.
- Use `crisol-plot-render` for SVG/PNG/PDF instead of screenshotting a window.

## New clients

- Python: `pip install crisol-workbench`; see [Python](../guide/python.md).
- Web: `npm install crisol`; see [Web and remote](../guide/web.md).
- C: `include/crisol.h`; the ABI ships with the GitHub release.
- Agent: `crisol-mcp`; see [Agents and DevTools](../guide/agents.md).

## Upgrade to 1.15

`1.15.0` is the security-hardening release:

- `Automation::replay` now takes `&Permissions`. Trusted local flows use
  `&Permissions::read_write()`; untrusted recordings need an allow-list.
- A non-loopback `crisol-remote` bind requires `--token` or `CRISOL_REMOTE_TOKEN`.
- Install extensions with an `alloc` export; the fixed data-offset fallback is gone.
- Prefer `CRISOL_CONFIRM_FILE` over the legacy `CRISOL_CONFIRM` environment variable.
- `crisol-core` moves to `1.4.0`; update the exact pin if you depend on it directly.

## Compatibility promises

- `crisol` and the UI line follow `1.x`; `crisol-core` has its own version and exact pin.
- `HostSpec` and the host protocol reject a newer version with an error.
- The extension ABI is `0.15`; a manifest declares its supported range.
- Python wheels are abi3 for CPython 3.9+; the npm package is ESM.

## Checklist

- [ ] Replace literal colors and radii with `theme` and `style` tokens.
- [ ] Add `ThemeState`, `Documents`, and a `CommandRegistry`.
- [ ] Choose the data connectors by feature, not by copying a reader.
- [ ] Add a screenshot or `app.step` test for the Python/web path.
- [ ] Run `cargo xtask check --allow-missing` before tagging.
