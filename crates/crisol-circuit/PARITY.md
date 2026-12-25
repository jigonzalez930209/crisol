# Parity notes

`crisol-circuit` reproduces velo-circuit 1.3.0. The parity suite (`tests/parity.rs`)
compares the two outputs byte for byte. This file records where the port follows the
reference deliberately, including its quirks, and the few places where Rust cannot or
should not follow it.

## Reference behaviour kept on purpose

- **Numbers print with JavaScript semantics.** Every number in SVG output and labels goes
  through `Number.prototype.toString` (`12 * 0.65` prints as `7.800000000000001`, `1e21`
  as `1e+21`), and serialized parameters use `toExponential(4)` with ties rounded away
  from zero. See `src/js.rs`.
- **Offsets are UTF-16 code units.** Token positions, spans, and lint ranges count like
  JavaScript strings. Spans refer to the trimmed input, while "end of input" positions
  use the untrimmed length, as in the reference.
- **Whitespace is JavaScript's `\s`.** It includes U+FEFF and excludes U+0085.
- **The style block of an exported SVG lands in the first nested `<svg>`.** The reference
  inserts it with `String.replace('</svg>', …)`, which replaces only the first match: the
  first node's symbol. The port does the same so exports are identical.
- **`{,5}` parses as one value.** A leading comma in a parameter list adds no empty slot.
- **The DSL editor lint shows parse errors only.** `lintDslDocument` was meant to add
  missing-parameter and structure errors, but its guard (`'type' in parse`) is true for
  every AST, so the reference editor never shows them. `lint_dsl_document` keeps that
  behaviour; `lint_editor_ast` gives the full pass. This is a bug in the reference and
  should be fixed there first, then here, so the two stay equal.
- **`renderDslPreviewSvg` ignores `height`.** Previews size by width only.

## Differences

- **Element ids are `u64`.** Ids above 2^53 keep the nearest double, as `parseInt` does;
  ids at or above 2^64 are a parse error instead of an imprecise float.
- **Element kinds are an enum.** The reference stores the code as a string, so
  `circuitFromJson` accepts an unknown code and carries it on. The port returns `None`
  for a stored circuit with an unknown or missing code.
- **Lone surrogates.** A non-BMP character in the DSL is reported whole in a lex error;
  JavaScript reports half of the surrogate pair.
- **Absent DOM helpers.** `downloadTextFile`, `copyTextToClipboard`, and
  `flashButtonLabel` act on a browser. Their egui equivalents arrive with the editor
  (see the roadmap).
- **The canvas draws open stubs and undoes parameters.** `CircuitEditorUi` draws a short
  lead at the open side of a parallel group, to insert there, and a value typed in it is
  an undo step (`CircuitEditor::edit_params`). `update_params` is not one, as in the
  reference.
- **Labels do not run into each other.** Where the parameter values of neighbours would
  overlap, the interactive canvas writes one to a line. The SVG keeps them on one line, as
  the reference does.
- **Downloads are standalone.** The SVG and PNG of the export panel go through
  `standalone_svg`: colors in place of CSS variables, a size in pixels, and room for the
  labels. The renderers themselves stay byte-identical.
