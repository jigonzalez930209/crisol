# Circuit editor

>  Live page: <https://jigonzalez930209.github.io/crisol/guide/circuits.html>

`crisol-circuit` is a Boukamp DSL circuit editor for electrochemical impedance spectroscopy (EIS), ported from `velo-circuit` 1.3.0 with an `egui` canvas, presets, DSL editor, and catalog grid view.

## Installation

Add `crisol-circuit` to your `Cargo.toml`:

```toml
[dependencies]
crisol-circuit = "1.1"
```

For headless parsing, validation, layout, and SVG export without `egui`:

```toml
[dependencies]
crisol-circuit = { version = "1.1", default-features = false }
```

## Headless DSL, validation, and SVG export

```rust
use crisol_circuit::{parse_boukamp, render_dsl_preview_svg, DslPreviewOptions, ThemeMode};

let ast = parse_boukamp("R0{10}-p(R1{100},C1{1e-5})-Wo2{0.05,0.1}").expect("valid DSL");
assert_eq!(ast.elements().len(), 4);

let svg = render_dsl_preview_svg(
    "R0-p(R1,C1)-Wo2",
    &DslPreviewOptions {
        theme_mode: ThemeMode::Dark,
        show_params: true,
        ..Default::default()
    },
);
assert!(svg.is_some_and(|s| s.starts_with("<svg")));
```

## SVG and PNG files

`render_dsl_preview_svg` and `build_download_circuit_svg` give the SVG of the reference library, which uses CSS variables and is meant for a web page. For a file that Inkscape, Illustrator, or a document can open, pass it through `standalone_svg`: it writes the colors in place, gives the picture a size, and widens it where a label sticks out.

```rust
use crisol_circuit::export::{build_download_circuit_svg, render_circuit_png, standalone_svg};

let svg = build_download_circuit_svg("R0{10}-p(R1{100},C1{1e-5})", Default::default()).expect("valid DSL");
let file = standalone_svg(&svg);
assert!(file.contains("width=\"332\""));

let png = render_circuit_png(&svg, 2.0).expect("png");
assert!(png.starts_with(b"\x89PNG"));
```

`render_circuit_png` (feature `png`, on by default) does this by itself and embeds its font, so the picture is the same on every machine and in a browser.

## Embedding the egui editor

`CircuitEditorUi` bundles the canvas, pan/zoom, selection, keyboard shortcuts, popovers, DSL editor, diagnostics, export panel, and catalog grid behind three presets:

- **`EditorPreset::Minimal`**: canvas, pan/zoom, selection, keyboard shortcuts.
- **`EditorPreset::Lite`**: `Minimal` plus element picker, context menu, floating selection bar, and inline parameter editor.
- **`EditorPreset::Extended`**: `Lite` plus top toolbar, right sidebar (`DSL`, `Diagnostics`, `Export`), and catalog grid view.

```rust,no_run
use crisol_circuit::ui::{CircuitEditorUi, EditorPreset};

let mut editor = CircuitEditorUi::new(
    EditorPreset::Extended,
    Some("R0{10}-p(R1{100},C1{1e-5})-Wo2{0.05,0.1}"),
);

// Inside your eframe/egui update loop:
// editor.show(ui);
```

## DSL editor and equation chips

The `dsl_editor` module provides context-aware completion (`compute_completions`), syntax highlighting (`highlight_dsl`), and flattened equation chips (`build_equation_chips`). In the `Extended` sidebar, users can switch between syntax-highlighted **Text** mode (with live autocomplete and lint diagnostics) and **Chips** mode (visual element chips with vector icons).

## Catalog grid view

`default_catalog()` provides standard EIS equivalent circuits (Randles, CPE-Randles, Warburg open/short, Voigt, Coated Metal, Gerischer, Cole-Cole, Havriliak-Negami, Inductive Loop). In `Extended` mode, clicking **Catalog** in the top toolbar opens the searchable, category-filtered card grid with live circuit previews.

## Running the examples (local & web)

The same interactive gallery app (`examples/editor/app.rs`) runs natively on the desktop and in the browser via WebAssembly, with tabs for **Extended**, **Lite**, **Minimal**, **DSL & Chips**, **Catalog**, and **All 11 Kinds**.

### Live web demo

<div style="border: 1px solid var(--vp-c-divider); border-radius: 8px; overflow: hidden; margin: 16px 0;">
  <iframe
    src="../demo/circuit/index.html?example=extended&embedded=0"
    title="crisol-circuit interactive examples"
    style="width: 100%; height: 680px; border: 0; display: block;"
    loading="lazy"
  ></iframe>
</div>

Open an example directly in a new tab:
<a href="../demo/circuit/index.html?example=extended" target="_blank" rel="noopener">Extended</a> ·
<a href="../demo/circuit/index.html?example=lite" target="_blank" rel="noopener">Lite</a> ·
<a href="../demo/circuit/index.html?example=minimal" target="_blank" rel="noopener">Minimal</a> ·
<a href="../demo/circuit/index.html?example=dsl" target="_blank" rel="noopener">DSL &amp; Chips</a> ·
<a href="../demo/circuit/index.html?example=catalog" target="_blank" rel="noopener">Catalog</a> ·
<a href="../demo/circuit/index.html?example=all-elements" target="_blank" rel="noopener">All 11 Kinds</a>

### Local desktop app

```bash
cargo run -p crisol-circuit --example editor
# Or jump straight to a specific example and theme:
cargo run -p crisol-circuit --example editor -- example=catalog theme=dark
```

### Build and serve the web demo locally

```bash
cd docs-site
npm run build:circuit-demo
npm run dev
# Or serve the standalone WASM folder directly:
python3 -m http.server 8080 --directory docs-site/public/demo/circuit
```
