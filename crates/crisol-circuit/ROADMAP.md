# crisol-circuit roadmap

The port of velo-circuit 1.3.0, part by part. Each part ends with parity tests against
the reference before the next starts. The crate is `publish = false` until every part is
done; then it is published once, as `1.0.0`, on its own version line.

| Part | Scope | Reference sources | Status |
|------|-------|-------------------|--------|
| 1 | Model, DSL, validation, layout, SVG | `domain/`, `parser-bridge/`, `layout/`, `render-svg/`, `editor/circuit-export.ts`, `editor/export-utils.ts` | Done: byte parity |
| 2 | Editor state: store, commands, history, AST edits | `state/store.ts`, `domain/commands.ts`, `domain/translator.ts`, `editor/commands-builder.ts`, `editor/core.ts` | Done: 7,440 event and state checks (`tests/editor_parity.rs`) |
| 3 | egui canvas: symbols, wires, labels, grid, themes | `render-svg/*` drawn with `egui::Painter` | Done: pixel parity (`tests/canvas_pixels.rs`) |
| 4 | Interaction plugins and presets (`minimal`, `lite`, `extended`) | `plugins/*`, `editor/interaction.ts`, `editor/toolbar.ts`, `editor/panels.ts` | Done: `tests/interaction_parity.rs` |
| 5 | DSL editor: highlighting, completion, lint, equation chips | `editor/dsl-*.ts`, `editor/element-symbol-icon.ts` | Done: `tests/dsl_editor.rs` |
| 6 | Catalog grid view | `grid/*` | Done: `tests/grid_view.rs` |
| 7 | Example app, docs page, release wiring, publish 1.0.0 | adapters' behaviour, docs | Done: `examples/editor`, `docs-site/guide/circuits.md`, CI & release wired |

## How pixel parity is checked

- **Part 1** compares text: the reference library runs over a fixed and a seeded random
  corpus (`parity/generate.mjs`), and the Rust output must match it byte for byte.
- **Part 3 onwards** compares pixels: the reference SVG is rasterized with `resvg` and
  compared with the egui frame rendered headlessly, with the same snapshot tooling as the
  rest of crisol. Interactions are compared as state: the same event sequence must give
  the same AST, DSL, selection, and viewport as the reference store.
