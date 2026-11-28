# Migrating to `crisol-core`

`crisol-core 0.2.0` is the egui-free base extracted from Crisol 0.1.3. The UI keeps its
public API through `crisol::core` and the existing modules, so most applications only
need to change the dependency and the few types listed here.

## 1. Add the dependency

```toml
[dependencies]
crisol-core = "0.2.0"
# or, while both crates are in the workspace:
crisol-core = { path = "crates/crisol-core", version = "=0.2.0" }
```

The default features are `serde`, `data`, `spec`, `protocol`, `extensions`, `agent`,
`storage`, `state`, `jobs`, and `threads`. Add connectors explicitly:

```toml
crisol-core = { version = "0.2.0", features = ["csv", "workbook"] }
```

`sqlite` is native-only. `schema` adds JSON Schema generation.

## 2. Type replacements

| 0.1.3 | 0.2.0 core | Notes |
|---|---|---|
| `egui::Color32` in `Theme` | `crisol_core::Rgba` | Same four premultiplied bytes; `to_array`/`from_array` are lossless. The UI `Theme` adapter still exposes `Color32`. |
| `egui::Key`, `egui::Modifiers` | `crisol_core::commands::{Key, Modifiers}` | `crisol::commands::from_egui_key` and `from_egui_modifiers` convert. |
| `registry.shortcut(ctx, context)` | `crisol::commands::shortcut(&mut registry, ctx, context)` | The adapter consumes only the keys the core claims. |
| `registry.palette_items(context)` | `registry.palette_entries(context)` | Returns `PaletteEntry`; map it to your widget. `command_palette_items` still returns `PaletteItem`. |
| `app::session::atomic_write` | `crisol_core::storage::atomic_write` | Returns `StorageError`, not `String`. |
| `Theme::border_stroke()` | UI adapter | The core has no `Stroke`; use `Stroke::new(1.0, color32(theme.border))`. |
| `WhenContext`/`When` | same names in `commands` | Syntax and offsets unchanged. |

The UI re-exports every 0.1.3 path, so an application that only uses `crisol::data`,
`crisol::theme`, `crisol::metrics`, `crisol::localization`, `crisol::app`, or
`crisol::commands` compiles unchanged.

## 3. Time and threads

- Time enters through `Clock`. Use `ManualClock` in tests and `SystemClock` on native.
  Nothing in the core sleeps or reads a wall clock on its own.
- `threads` is on by default. Without it the core has no `std::fs`, `Instant`, or worker
  threads; `JobQueue::run_next` runs jobs cooperatively for wasm.
- File I/O (`Localizer::load`, `Workspace::load`, connector `open` methods, extension
  `load`, and `atomic_write`) exists only with `threads`.

## 4. Persistence

All versioned files carry `version` and reject a newer one:

- workspace, stash, journal, layout: `crisol_core::state`
- keybindings: `crisol_core::commands::Keybindings`
- protocol hello: `crisol_core::protocol::PROTOCOL_VERSION = 1`
- host spec: `crisol_core::spec::SPEC_VERSION = 1`
- extension API: `crisol_core::extensions::HOST_API_VERSION = "0.15"`

`tests/migrations.rs` loads a v1 fixture for each format, migrates it, and round-trips
it. A v0 workspace (missing `version`) is migrated to v1.

## 5. Rollback

Every phase is reversible by one line: pin the previous core version.

```toml
crisol-core = "=0.1.3"
```

The UI never names `crisol_core` outside `src/core.rs`, so a rollback only touches that
facade and the manifest.

## 6. Checklist

- [ ] Replace direct `crisol_core::<module>::<internal>` imports with `crisol::core::*`
      or the public core path.
- [ ] Convert colors at the UI boundary with `Rgba::to_array`/`from_array`.
- [ ] Convert keys with the adapter; do not compare `egui::Key` to `Key`.
- [ ] Replace `atomic_write(...).map_err(|e| e.to_string())` with the `StorageError`.
- [ ] Run `cargo xtask core-check`, `cargo xtask spec-check`, and `cargo test --workspace`.
- [ ] Run `cargo xtask pixels --local` (or the reference container) if the UI changed.
