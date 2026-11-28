# Changelog: crisol-core

## 1.2.0

Track B data fabric:

- `polars` feature with `PolarsSource`, a paged DataFrame backend validated by the
  conformance suite.

## 1.1.0

Track A streaming support:

- `MinMaxPyramid::tiles_in_x` and `polyline_in_x` select the finest tiles for a visible
  x range.
- `MinMaxPyramid` implements `Debug`.

## 1.0.0

API freeze candidate. The public surface is documented and linted:

- every growable public enum/public-field struct is `#[non_exhaustive]`;
- configuration types implement `Default`;
- every public item has a compiling doctest (240 items);
- every error is a `thiserror` type, `Send + Sync + 'static`;
- jobs/events, the spec/protocol, extension manifests, and agent permissions are
  part of the stable core;
- line coverage 85 % and branch coverage 75 % are enforced.


## 0.2.0

Commands and input leave egui:

- `commands`: `Command`, `CommandId`, `ArgKind`, `ArgSchema`, `When`, `WhenContext`,
  `CommandRegistry`, `CommandState`, `BindingConflict`, and the versioned keybindings
  file. The registry resolves `Ctrl+K Ctrl+S` sequences with a caller-supplied clock.
- `Key`, `Modifiers`, `KeyChord`, and `KeySequence`: a complete mirror of `egui::Key`
  0.37, stable `Display`/`FromStr`, and logical platform-key matching.
- `PaletteEntry`: the palette metadata without the widget.
- The UI adapter maps egui keys/modifiers and consumes only the keys the core claims.
- The 0.1.3 keybinding table is reproduced exactly by
  `crates/crisol-core/tests/keybindings_golden.rs`.
- `threads` feature: without it, native file I/O and `Instant` are not compiled; tests
  use `ManualClock`.


## 0.1.3

First published version. Extracted from Crisol 0.1.3 without changing a pixel, a token,
or a data result:

- `color`: `Rgba`, the lossless premultiplied counterpart of `egui::Color32`.
- `data`: `Dataset`, `Column`, `DataSource`, the query language, CSV, workbook, Arrow
  IPC, Parquet, SQLite, ring, channel, streaming series, linked selections, pyramids,
  and the `conformance` suite.
- `theme`: the nine palettes, `ThemeId`, `ThemeMode`, contrast helpers, and Theme Studio.
- `metrics`: every chrome size and `round_to_pixels`.
- `locale`: the Fluent-shaped English/Spanish dictionaries, plurals, and RTL detection.
- `storage`: atomic writes, `SessionPaths`, and the versioned envelope.
- `time`: `Clock`, `SystemClock`, `ManualClock`, and the wasm performance clock.
- `error`: the core error envelope.
