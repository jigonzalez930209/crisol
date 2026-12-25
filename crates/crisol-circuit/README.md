# crisol-circuit

> A Crisol plugin with its **own version line** (`1.x`), independent of the crisol UI
> line, like the chemistry plugins. It is the Rust port of
> [velo-circuit](https://github.com/velosci/velo-circuit) 1.3.0.

A Boukamp DSL circuit editor for electrochemical impedance spectroscopy (EIS): parser,
validation, layout, symbols, SVG export, and an `egui` canvas editor with presets
(`Minimal`, `Lite`, `Extended`), syntax-highlighted DSL editor, equation chips, and
catalog grid view. The headless output is byte-identical to velo-circuit for the same input.

```rust
use crisol_circuit::{parse_boukamp, render_dsl_preview_svg, DslPreviewOptions, ThemeMode};

let ast = parse_boukamp("R0{10}-p(R1{100},C1{1e-5})-Wo2{0.05,0.1}").expect("valid DSL");
assert_eq!(ast.elements().len(), 4);

let svg = render_dsl_preview_svg(
    "R0-p(R1,C1)-Wo2",
    &DslPreviewOptions { theme_mode: ThemeMode::Dark, show_params: true, ..Default::default() },
);
assert!(svg.is_some_and(|svg| svg.starts_with("<svg")));
```

`standalone_svg` turns that SVG into one that Inkscape or a document can open, and
`render_circuit_png` (feature `png`) makes a PNG with its own embedded font.

## Element types

| Code | Element | Params |
|------|---------|--------|
| `R` | Resistor | 1 |
| `C` | Capacitor | 1 |
| `L` | Inductor | 1 |
| `Q` | CPE | 2 |
| `W` | Warburg (infinite) | 1 |
| `Ws` | Warburg (short) | 2 |
| `Wo` | Warburg (open) | 2 |
| `G` | Gerischer | 2 |
| `Pdw` | Parallel Diffusion Warburg | 4 |
| `CC` | Cole-Cole | 3 |
| `HN` | Havriliak-Negami | 4 |

Series is `-`, parallel is `p(a,b,…)`, and parameters go inline in braces (`Q1{5e-5,0.8}`)
or legacy brackets (`Q1[5e-5,0.8]`).

## Parity

`tests/parity.rs` checks more than 10 000 outputs over 464 circuits (a curated set and a
seeded random corpus, including malformed input) against goldens produced by the
reference library: tokens, ASTs, errors, serialization, validation, diagnostics, lint,
parameter resolution, layout, JSON, and every SVG renderer and theme. To regenerate the
goldens from a velo-circuit checkout:

```sh
(cd /path/to/velo-circuit && pnpm install && pnpm build)
node crates/crisol-circuit/parity/generate.mjs /path/to/velo-circuit
```

[PARITY.md](PARITY.md) lists the few documented differences, and [ROADMAP.md](ROADMAP.md)
tracks the port part by part.
