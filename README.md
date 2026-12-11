# Crisol

[![crates.io](https://img.shields.io/crates/v/crisol.svg)](https://crates.io/crates/crisol)
[![docs.rs](https://img.shields.io/docsrs/crisol)](https://docs.rs/crisol)
[![CI](https://github.com/jigonzalez930209/crisol/actions/workflows/ci.yml/badge.svg)](https://github.com/jigonzalez930209/crisol/actions/workflows/ci.yml)
[![Docs](https://github.com/jigonzalez930209/crisol/actions/workflows/docs.yml/badge.svg)](https://github.com/jigonzalez930209/crisol/actions/workflows/docs.yml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

A desktop workbench shell for [egui](https://github.com/emilk/egui): reusable IDE-style
components plus the application runtime that new desktop projects start from.

> **Crisol 1.17.1** repaints after Windows frame changes and adds the `CRISOL_FRAME_DEBUG` overlay; **1.17.0** adds document-safe saving, document link checks, native dialogs, a settings store, translation catalogs and bounded SVG parsing; **1.16.6** sized popup menus to their content; **1.16.5** centred the settings-dialog tabs and ships wasmtime 48.0.11; **1.16.4** kept the y-axis margin steady when tick labels change digits; **1.16.3** kept text and icons crisp at fractional zooms; **1.16.0** made measurement labels draggable; **1.15.0** was the security-hardening release for the 1.x line. It closes all
> 58 findings in [`SECURITY_AUDIT.md`](SECURITY_AUDIT.md), keeps **`crisol-core 1.5.0`**
> on its exact pin, and publishes the UI line, extension SDK, and chemistry patches
> together. The workbench still re-exports every old path, and the remote server,
> host, extensions, agent, and fuzz targets remain headless. See
> [`docs/CORE.md`](docs/CORE.md) and
> [`docs-site/reference/security-hardening.md`](docs-site/reference/security-hardening.md).

**[Documentation and live demos →](https://jigonzalez930209.github.io/crisol/)**
Every page runs the real library in your browser through WebAssembly.

![The workbench in GitHub Light](https://raw.githubusercontent.com/jigonzalez930209/crisol/main/docs-site/public/workbench.png)

- **Components:** nine themes, size tokens, an undecorated window with a custom title
  bar and menus, the document tab strip with the mode switch, the explorer tree, the
  split view, modal prompts, the settings scaffold, the command palette and Quick Open,
  the keyboard menu, the status bar, buttons and form controls, and an icon cache (UI
  glyphs and the VS Code Material file icons).
- **Runtime:** `ThemeState` (follow system, reduced motion), `Documents` (tab order,
  active document, dirty query), `Keymap` (ordered shortcuts that consume handled keys),
  `CloseGuard` (unsaved-changes prompt), and `show_workbench` (the fixed panel order).
- **Charts:** `components::plot::Plot` with lines, areas, steps, scatter, bars, error
  bars, fits, two y axes, log scales, SVG/PNG/PDF export, pie/donut, candlesticks, heatmaps,
  radar, gauges, waterfalls, 13 legend hover animations, and a streaming direction arrow.
  `components::plot::Plot3D` adds an orbit camera, surfaces, 3D bars and scatter, and the
  same legends, hover feedback, animations, and export. Run the native gallery with
  `cargo run --example plot3d`, or a live docs scene with
  `cargo run --example scenes -- scene=plot-3d`.
- **Data viewer:** `components::viewer::FileViewer` for Excel workbooks with sheet tabs
  (XLSX/XLSM/XLS/XLSB/ODS), CSV and TSV, and virtualized plain-text viewing.
- **Icons:** 2,410 Lucide SVGs (ISC, lucide-static 1.77.0) plus the workbench UI glyphs, resolved by name
  through one tinted texture cache.
- **Components:** a shadcn-style layer with builders, shared variants, and stateful
  controls: `Button`, `IconButton`, `IconPreview`, `TextField`, `TextArea`, `Switch`, `Checkbox`,
  `Select`, `Stepper`, `SegmentedControl`, `Badge`, `Banner`, `Card`, `Separator`,
  `StatusBar`, `MenuItem`, `TabStrip`, `CommandPalette`, `Tree`, and dialogs. The
  original function API stays available.

The crate holds the shell plus reusable content components: charts and a data viewer.
It ships no editor or document renderer. Components take translated strings and return
events; the application owns the state and one `Command` enum.

- **Core:** [`docs/CORE.md`](docs/CORE.md) and the normative [`docs/CORE_SPEC.md`](docs/CORE_SPEC.md).
- **Specification:** [`WORKBENCH.md`](WORKBENCH.md) gives every size, color, order, and
  behavior.
- **Component guide:** [`docs/COMPONENTS.md`](docs/COMPONENTS.md) and
  [`examples/catalog`](examples/catalog).
- **Icon guide:** [`docs/ICONS.md`](docs/ICONS.md).
- **Complete example:** [`examples/showcase`](examples/showcase) uses the runtime; the
  data viewer and charts have runnable examples in [`examples/viewer`](examples/viewer)
  and [`examples/scenes`](examples/scenes).
- **Starter application:** [`templates/app`](templates/app), generated with `cargo
  generate` or `cargo xtask new`.

```bash
cargo run --example showcase -- /path/to/folder
cargo run --example catalog                      # live component catalog
cargo test
UPDATE_SNAPSHOTS=1 cargo test --test snapshots   # after an intended visual change
cargo clippy --all-targets -- -D warnings
cargo xtask template-check                       # generated starter still compiles
cargo xtask core-check                           # core dependency guard, matrix, miri, coverage, dry-run
cargo xtask headless                             # GPU-free crates and the report fixture
cargo xtask docs-check                           # docs versions, skill, and examples
cargo xtask spec-check                           # every active requirement has a test
```

## Documentation

The complete guide lives in [`docs-site`](docs-site) (VitePress):

```bash
cd docs-site
npm install
npm run dev          # local preview
npm run build        # static site in .vitepress/dist
npm run build:demo   # rebuild the wasm component catalog
npm run check-examples
```

The guide embeds a live WebAssembly build of `examples/catalog` at `/guide/live-demo`
and an editable playground at `/guide/playground` (`web/` is the wasm entry point).
`cargo xtask docs-check` audits versions and local links, regenerates the agent skill, and
runs every runnable documentation example.

The 1.x line ships the command registry, docking workspace, typed data fabric, GPU plot
engine, declarative host, Python and web bindings, agents, extensions, chemistry, and the
headless report renderer. The current roadmap and the excluded NO-GO work are in
[`ROADMAP_FEATURES.md`](ROADMAP_FEATURES.md); the core publication history is in
[`ROADMAP_CORE.md`](ROADMAP_CORE.md).

Rust API docs are generated by rustdoc and checked with warnings denied:

```bash
cargo doc --workspace --no-deps --open
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
```

The tests drive every component through `egui_kittest`. They click widgets found by
their accessible name, press keys, drag, and compare PNG references in
`tests/snapshots/`. WORKBENCH.md §15 lists what each file covers.

## Use it with AI agents

[`skills/crisol`](skills/crisol/SKILL.md) is an
[agent skill](https://agentskills.io) that teaches coding agents to build apps with this
crate: setup, the `WorkbenchApp`/`Command` model, a compiling minimal app, the design
rules, and the whole guide as Markdown.

```text
/plugin install crisol --marketplace jigonzalez930209/crisol   # Claude Code
npx skills add jigonzalez930209/crisol                                 # Codex, Cursor, Gemini, Copilot…
```

Claude.ai: upload `crisol-skill.zip` from the latest release. More options:
[Use with AI agents](https://jigonzalez930209.github.io/crisol/guide/ai-agents.html).

## Start a new application

Without a checkout, use the published template:

```bash
cargo install cargo-generate
cargo generate --git https://github.com/jigonzalez930209/crisol \
  --subfolder templates/app --name my-app
cd my-app
cargo run
```

From a checkout, `cargo xtask new` fills the local dependency path automatically:

```bash
git clone https://github.com/jigonzalez930209/crisol
cd crisol
cargo xtask new ../my-app --title "My App"
cd ../my-app
cargo run
```

Both copy [`templates/app`](templates/app) and replace the package name, window
title, and the path to this crate. The result compiles as-is and is deliberately
domain-neutral: title bar and menus, tabs, a navigator, a placeholder content screen,
status bar, command palette, settings, theme switching, shortcuts, atomic settings
persistence, and unsaved-changes prompts for both the window and dirty tabs. The
product seams are `src/model.rs` (`TabData`), `src/content.rs` (the screen), and
`App::save_tab` (persistence). Read [`docs/NEW_PROJECT.md`](docs/NEW_PROJECT.md).

## Python

```bash
pip install crisol-workbench
```

```python
from crisol import Workbench, Label, Button

app = Workbench(title="My App")
app.add(Label("Hello from Python"), Button("go", "Go"))

@app.on("go")
def go(ctx):
    ctx.toast.success("Saved")

app.run()
```

See the [Python guide](https://jigonzalez930209.github.io/crisol/guide/python.html).

## Theme Studio and global

Theme Studio imports VS Code color themes, checks WCAG AA live, and exports JSON tokens
or CSS variables. Fluent-shaped localization with English and Spanish dictionaries,
plural rules, runtime switching, font fallbacks, and the accessibility report are in the
[Theme Studio and global guide](https://jigonzalez930209.github.io/crisol/guide/theme-and-global.html).

## Extensions

```toml
[dependencies]
crisol-extensions = "1.17"
```

Sandboxed WebAssembly extensions with a versioned manifest, capability grants, a host
API, a manager view, hot reload, and C and Rust examples live in
`crates/crisol-extensions`.

See the [Extensions guide](https://jigonzalez930209.github.io/crisol/guide/extensions.html).

## Chemistry plugins

```toml
[dependencies]
crisol-chem2d = "1.0"   # 2D structure editor, SMILES and molfile, SVG/PNG export
crisol-mol3d = "1.0"    # 3D molecular and crystal viewer, offscreen renderer
crisol-circuit = "1.0"  # Boukamp DSL EIS circuit editor, SVG export, egui canvas
```

Four optional crates: `crisol-chem-core` (the shared document model, reactions, spectra,
selection bus, events, and background jobs), `crisol-chem-model` (the stable facade used
by both views), `crisol-chem2d`, and `crisol-mol3d`. See the
[Chemistry plugins guide](https://jigonzalez930209.github.io/crisol/guide/chemistry.html).

## Agents and DevTools

The MCP server exposes the spec, commands, accessibility tree, and patches with a
read-only-by-default permission model:

```bash
cargo run -p crisol-agent --bin crisol-mcp -- --spec app.json --read-only
```

The agent panel, automation replay, and the six-tab DevTools (journal, state, inspector,
theme, performance, accessibility) are described in the
[Agents guide](https://jigonzalez930209.github.io/crisol/guide/agents.html).

## Web and remote

```bash
npm install crisol
```

`createWorkbench` mounts the same spec on a canvas with WebAssembly; `connectRemote`
renders a host running on a server over WebSocket. The C ABI in
`crates/crisol-c/include/crisol.h` exposes the host to C, C++, Go, Zig,
and C#. The Go reference client is in `clients/go`. The C ABI is `publish = false` on
crates.io: it ships only as a GitHub release archive (`crisol-c-<platform>.zip`).

See the [Web and remote guide](https://jigonzalez930209.github.io/crisol/guide/web.html).

## Declarative host

The separate [`crisol-host`](crates/crisol-host) crate runs an
application described as a versioned JSON spec, applies JSON-pointer patches, and speaks
a framed protocol from stdio, sockets, or a sidecar:

```bash
cargo install crisol-host --features full
crisol --spec app.json
```

See the [host guide](https://jigonzalez930209.github.io/crisol/app/host.html).

## Use it as a dependency

```toml
[dependencies]
crisol = "1.17.1"
# or the latest main:
# crisol = { git = "https://github.com/jigonzalez930209/crisol" }
```

The crate builds on egui and eframe **0.37** from crates.io and re-exports both
(`crisol::egui`, `crisol::eframe`); use the re-exports, or the same 0.37
versions, so your app links one copy. Disable the ~5 MB Material file icons with
`default-features = false` if your app has no files, and add the `plot`, `plot3d`,
`viewer`, `serde`, and data-connector features you use. CSV, workbook, ring, and channel
are default; Arrow, Parquet, and SQLite are opt-in.

```rust
use crisol::{egui, eframe, metrics::*, theme, Icons, ThemeId};

fn main() -> eframe::Result {
    eframe::run_native("App", crisol::native_options("App"),
        Box::new(|cc| { theme::apply_theme(&cc.egui_ctx, ThemeId::GithubLight, false); Ok(Box::new(App::default())) }))
}
```

Then implement `crisol::app::WorkbenchApp` for the fixed panel order, or call
the panels directly. For product screens, use the component builders:

```rust
use crisol::components::prelude::*;

TextField::new(&mut state.name).label("Name").show(ui);
if Switch::new(&mut state.wrap).label("Word wrap").show(ui) {
    state.dirty = true;
}
if Button::new("Save").show(ui).clicked() {
    state.save();
}
```

See WORKBENCH.md §3 and §13, [`docs/COMPONENTS.md`](docs/COMPONENTS.md), and
[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

## Source layout

```text
src/
├── foundation/     sizes, theme tokens, UI, Lucide and Material icon caches
├── chrome/         window, title bar, tab strip, status bar, split view
├── widgets/        the function API: buttons, controls, dialogs, palette, settings, tree
├── components/     builder API, variants, tones, charts, file viewer, composite blocks
└── app/            optional runtime: theme state, documents, keymap, close guard, shell
templates/app/      starter application copied by `cargo xtask new`
docs-site/          complete VitePress guide, component reference, charts, and recipes
web/                wasm entry point for the live in-browser component catalog
xtask/              repository tasks: new, check, snapshots, fmt
examples/showcase/  complete application using the runtime
```

Files stay under 500 lines and each layer only depends on the ones before it
(`foundation` → `widgets`/`chrome` → `components` → `app` → application).

## License

MIT OR Apache-2.0. The Material icons in `assets/material-icons` are MIT
(`assets/material-icons/LICENSE`). The Lucide icons in `assets/lucide-icons` are ISC
(`assets/lucide-icons/LICENSE`). Workbook parsing uses `calamine` (MIT).

## Origin

Crisol began as [`egui-workbench`](https://github.com/jigonzalez930209/egui-workbench),
now archived. The old repository keeps the 1.3.0 history and releases; Crisol starts a
the Crisol line; `crisol-core` is now the egui-free base and the UI depends on it.
