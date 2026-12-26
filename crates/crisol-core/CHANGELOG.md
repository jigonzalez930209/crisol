# Changelog: crisol-core

## 1.7.0

- Feature `schema`: the spec types implement `JsonSchema` of `schemars` 1 instead of 0.8. The JSON
  Schema of `HostSpec` is still draft 7 and says the same; the `kind` of a widget is written with
  `const` instead of an `enum` of one value.
- `calamine` 0.41 and `rusqlite` 0.44. An application that uses `rusqlite` too needs a version
  with the same `libsqlite3-sys`.

## 1.6.0

- New: `Key::is_modifier`, `Capability::name`.
- **Behaviour:** `CommandSpec` without `enabled` is enabled; `RingBuffer::push` rejects a
  value of the wrong type; dates and times are written as calendar text; CSV keeps leading
  zeros as text and blank rows of one-column tables; a shortcut that is a prefix of another
  conflicts; history drops its oldest node when full.
- Fixed: modifier keys in chord sequences, unbound shortcuts not persisted, exact integer
  comparison, long `&&` / `||` chains, Arrow `LargeUtf8`, `Utf8View`, dictionary and
  `Date64` columns, plot pyramid truncation, job order, tab moves, atomic-write fallback.

## 1.4.1

- **Security:** the `workbook` feature uses `calamine` 0.39, which fixes
  RUSTSEC-2026-0628 (crafted `.xls` / `.xlsb` / `.ods` files could panic or drive an
  unbounded allocation). No API change.

## 1.4.0

Security hardening. The full audit matrix lives in `SECURITY_AUDIT.md`.

- **Breaking:** `History`, `Dataset`, `TextFile`, `Table`, and `FilterSettings` now
  validate untrusted deserialization; forged indices, cycles, impossible row counts, and
  oversized filter parameters are rejected or recomputed.
- **Breaking:** `CommandId` validates on deserialize; journal exports escape ids and
  arguments with JSON/Rust literals.
- **Breaking:** agent `Permissions` confirms are single-use and bound to the command id;
  `Debug` redacts the token.
- Query, `When`, JSON-pointer, and math-text parsers bound recursion; query chains and
  bracket lists cannot overflow the stack.
- `Patch::apply` rejects pointers deeper than 128 segments.
- `atomic_write` uses `0o600` files and `StoragePaths::create` uses `0o700` directories;
  the shared loader rejects files above 64 MiB.
- Zarr validation rejects separators, empty chunks, overflow, and oversized metadata.
- `JobQueue` runs at most eight workers and bounds its pending queue.
- `Layout::normalize` reassigns duplicate editor-group ids; `Workspace::normalize`
  normalizes named layouts.
- `History` stops at 50,000 nodes and rejects cyclic or out-of-range serialized trees.
- `FilterSettings` clamps Gaussian/window/order parameters before applying a filter.
- SQLite uses a five-second progress deadline and caps blob rendering at 1 MiB.
- `Element` deserialization accepts only 0 or 1..=118.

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
