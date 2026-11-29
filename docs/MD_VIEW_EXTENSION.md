# MD View extraction and Crisol extension plan

Source reviewed: `https://github.com/jigonzalez930209/md-view-rs` and the local checkout
`../md-view-rs` at `4eba022` (`1.0.0-rc.9`). This document extracts what Crisol needs,
what must be adapted, and what must not be copied.

## 1. Decision: native plugin, not a WASM extension

Crisol's WebAssembly extension ABI (`crisol-extensions`) can register a command, panel,
viewer **format id**, plot layer, log line, and read a granted file. It has no draw call,
texture upload, media import, or editor import. A WASM guest can therefore announce
"Markdown viewer" but cannot paint MD View's reading surface.

The correct integration is a native Crisol plugin:

1. `crisol-viewer` gains a `ViewerPlugin`/`ViewerInstance` contract, modelled on
   `crates/mdview-app/src/viewers/mod.rs`.
2. A new workspace crate, `crisol-md`, owns the Markdown AST, renderer, media, and
   optional editor. It is registered as a viewer plugin for `.md`/`.markdown`.
3. `crisol-md` also exposes `MarkdownView` as a `crisol_host::custom::CustomWidget`, so a
   `HostSpec` can embed it with `{"kind":"custom","widget":"md.view","props":{...}}`.
4. The WASM extension path remains for commands/metadata only.

This keeps the sandbox boundary: the native plugin is trusted application code, exactly
like `crisol-viewer`, and does not widen the guest ABI.

## 2. Source inventory

| MD View crate | Lines | Portable? | Crisol action |
|---|---:|---|---|
| `mdview-markdown` | 1,870 | **Yes.** Only `pulldown-cmark` 0.13. | Copy as `crisol-markdown`; keep the spanned AST and tests. |
| `mdview-syntax` | 579 | **Yes.** `syntect` + `two-face`. | Port as an optional `syntax` feature. |
| `mdview-table` | 808 | **Yes.** No dependencies. | Optional editable grid; Crisol already has a read-only table viewer. |
| `mdview-model` | 1,159 | **Yes.** `ropey`, `encoding_rs`. | Port with the editor, not the first preview slice. |
| `mdview-workspace` | 673 | **Yes.** `notify`, `ignore`. | Do not port; Crisol owns tabs/explorer. Reuse only if hot reload is added. |
| `mdview-render` | 5,593 | **Mostly.** egui + theme + media traits. | Adapt blocks/inline/layout/source map to `crisol-ui-kit` and `crisol-viewer`. |
| `mdview-media` | 7,933 | **Partly.** Heavy optional stack. | Split into `images`, `svg`, `math`, `mermaid`, `remote-images`; leave video/PDF out initially. |
| `mdview-theme` | 1,118 | **No, replace.** Uses `craft-ui`. | Map tokens to `crisol_ui_kit::theme::Theme`; derive table/code/quote tokens. |
| `mdview-editor` | 6,368 | **Mostly.** egui widget with model/syntax. | Phase 4: port against crates.io egui 0.37 and Crisol theme/style. |
| `mdview-ui` | 5,914 | **No, replace.** Shell, menus, tabs, i18n. | Crisol already has the workbench shell and components. |
| `mdview-app` | 12,610 | **No.** `craft-*` git crates, egui fork, cpal, installer/updater. | Do not copy. Keep the feature behaviour, not the implementation. |
| `mdview-i18n` | 479 | **Partly.** `craft-i18n`. | Crisol has localization; port only new strings. |

The reusable crates pass standalone today:

```bash
cd ../md-view-rs
cargo test -p mdview-markdown -p mdview-syntax -p mdview-table
```

## 3. Feature extraction

### 3.1 Markdown and GFM (must replicate)

From `mdview-markdown` and `mdview-render`:

- CommonMark 0.31 + GFM: headings with GitHub anchors, emphasis, strong, strikethrough,
  links, images, ordered/unordered/nested lists, task lists, block quotes, thematic
  breaks, fenced and indented code, GFM tables with alignment.
- GFM alerts: `NOTE`, `TIP`, `IMPORTANT`, `WARNING`, `CAUTION`.
- Footnotes: definitions, references, backlinks, definitions moved to the end.
- Front matter: YAML `---` and TOML `+++`, hidden from the rendered body.
- Math: `$…$`, `$$…$$`, ```` ```math ```` with source ranges.
- Safe inline HTML subset: `br`, `sub`, `sup`, `kbd`, `mark`, `ins`, `u`,
  `strong`, `em`, `del`; suppress `script`, `style`, `iframe`, `object`, `embed`.
- `<details>`/`<summary>` with Markdown inside; heading attributes; explicit heading ids.
- Spans: every block carries byte range and source lines for anchors, links, and scroll
  synchronization.
- Link classification: anchor, local file, `file:` URL, external, data, invalid.
- Virtualized reading layout, reading margins (5–40%), independent body/heading/code/
  table/equation sizes, source map, and block anchors.

Current Crisol `crisol-viewer` Markdown handles headings, paragraphs, code fences, and
basic text only. It has no tables, images, links, task lists, footnotes, alerts, math,
Mermaid, source map, or reuse of the AST.

### 3.2 Syntax highlighting (high value)

`mdview-syntax` detects by path, shebang, or content and highlights with GitHub
Prettylights light/dark colors. The cache is shared by editor and preview. Large files
disable highlighting above 2,000 lines or 1 MB.

Crisol action: port the crate with `syntect` and `two-face`, feature `syntax`. Keep the
language-name status, copy button, 19 px code line height, and horizontal scrolling.

### 3.3 Media and rich content (staged)

| Feature | Source | Crisol treatment |
|---|---|---|
| Local raster images | `mdview-media/src/image.rs` | Phase 2. Reuse `image` and Crisol file limits. |
| Static SVG | `mdview-media/src/svg.rs` | Phase 2. Keep sanitizer: no script, `foreignObject`, external `href`, entities; depth/node/size caps. |
| Remote images | `mdview-media/src/cache.rs` | Phase 2/3. HTTPS-only, 32 MB, 12 s, private-network block by default, disk cache keyed by URL hash + ETag. |
| LaTeX | `mdview-media/src/math.rs`, `ratex-*` | Phase 3 optional. MIT/Apache, KaTeX fonts, parse/layout errors show source. |
| Mermaid | `mdview-media/src/mermaid.rs`, `merman` | Phase 3 optional. MIT/Apache; no JS engine; render SVG with `resvg`; tier matrix. |
| Animated raster/SVG | `raster_anim.rs`, `svg_anim/` | Phase 3. Cap frames/bytes, 30 fps, pause offscreen/reduced motion. |
| PDF | `mdview-media/src/pdf.rs`, `hayro` | Separate plugin later; 512 MB/64 MP caps. |
| Video/audio | `mdview-media/src/video/` | **Do not port in this extension.** MPL-2.0 audio crates and a large codec surface require a separate licensing/security decision. |

### 3.4 Editor (separate milestone)

`mdview-editor` is a full virtualized editor: rope model, selection, grouped undo,
find/replace, go-to-line, wrapping, line numbers, bracket matching, indentation, large
mode, Markdown list/table/formula helpers, and scroll sync. It is 6,368 lines plus the
1,159-line model.

Crisol does not have a code editor. The first extension release should use the reading
viewer only; the editor is a later crate boundary, not a copy-paste of the app shell.
The port must use crates.io `egui` 0.37, not MD View's craft fork.

### 3.5 Shell features already covered by Crisol

Do not port `mdview-ui`/`mdview-app`:

| MD View feature | Crisol equivalent |
|---|---|
| Tabs, tab close, active tab | `Documents`, workbench tab strip |
| Explorer tree | Crisol explorer |
| Command palette, quick open | Crisol palette / command registry |
| Menus, status bar, dialogs, toasts | `crisol-ui-kit` |
| 9 themes, follow system, reduced motion | `crisol-ui-kit` themes |
| Settings storage | host/application settings |
| Single instance, updater, packaging | application/release layer |
| i18n | Crisol localization |

## 4. Target Crisol architecture

```text
crisol-viewer
  ViewerPlugin / ViewerInstance / ViewerRegistry::register
        ▲
        │
crisol-md  (new native crate)
  markdown/     <- mdview-markdown
  syntax/       <- mdview-syntax          feature "syntax"
  render/       <- adapted mdview-render  feature "preview"
  media/        <- images/svg             feature "images"
  media/math    <- ratex                  feature "math"
  media/mermaid <- merman                 feature "mermaid"
  editor/       <- mdview-model/editor    feature "editor" (later)
  MarkdownView  -> CustomWidget
```

Proposed public surface:

```rust
pub struct MarkdownView { /* parse cache, preview state, options */ }

impl MarkdownView {
    pub fn new() -> Self;
    pub fn set_source(&mut self, name: &str, source: &str);
    pub fn show(&mut self, ui: &mut egui::Ui) -> MarkdownEvent;
}

impl crisol_host::CustomWidget for MarkdownView { /* props + events */ }

pub struct MarkdownPlugin;
impl crisol_viewer::ViewerPlugin for MarkdownPlugin { /* .md/.markdown */ }
```

`MarkdownEvent` reports link activation, anchor jumps, copy, image lightbox, and math edit.
The host application owns navigation; the renderer never performs I/O.

`MarkdownView` props:

```json
{
  "path": "README.md",
  "source": "optional inline Markdown",
  "reading": { "margin_percent": 10.0, "body": 16.0, "headings": 32.0 },
  "media": { "remote": false, "private_networks": false }
}
```

Exactly one of `path` or `source` is required. A path is read through
`crisol_core::data::read_limited`; inline source is bounded by the same limit.

## 5. Security requirements to preserve

The extension must not regress the 1.15.0 audit:

- File reads: `read_limited` (bounded), reject non-regular files.
- Links: reject `javascript:`, `vbscript:`, `data:text/html`; external links are reported,
  never opened inside the renderer.
- HTML: safe subset only; suppress active containers. No scripts or webview.
- SVG: no scripts, `foreignObject`, external resources, entities; size/depth/node caps.
- Remote images: HTTPS only by default, private/loopback/link-local blocked unless
  explicitly enabled, source/time limits, content-type/format validation.
- Math/Mermaid: parse and layout errors show source; cap source bytes, output pixels, and
  cache entries.
- Large documents: preview disabled above 2 MB or 50,000 lines with a message; editor
  large mode above 10 MB or 200,000 lines; syntax off above 2,000 lines or 1 MB.
- Recursion: parser nesting cap 64, SVG depth 128, media graph/cycle caps.
- Texture/media cache: global byte budget (64 MB), eviction, generation counter.
- No I/O on the paint thread; no `unwrap`/`expect` in library paths.

## 6. Delivery slices and acceptance gates

### Slice A — Markdown AST and viewer contract

- Copy `mdview-markdown` as `crisol-markdown`; keep tests and doctests.
- Add `ViewerPlugin`/`ViewerInstance` to `crisol-viewer` and register the built-ins through
  it (no behavior change).
- Implement `MarkdownPlugin` with headings, paragraphs, emphasis, links, lists, quotes,
  code, tables, tasks, alerts, footnotes, rules, front matter, and safe HTML.
- Acceptance: parser tests, link classification tests, `egui_kittest` light/dark snapshot,
  workspace `cargo test`/clippy, no unwrap/expect, 500-line limit.

### Slice B — Reading quality and media

- Port syntax highlighting, theme mapping, reading margins/typography, source map,
  virtualized blocks.
- Add local images and static SVG behind `images`.
- Acceptance: snapshot parity with MD View fixtures, 10+ images/5 tables/5 diagrams end
  scroll test, 500-section p95 frame budget, security tests for SVG and path traversal.

### Slice C — Math, Mermaid, remote images

- Add optional `math`, `mermaid`, `remote-images` features.
- Acceptance: formula corpus, 22-diagram corpus, private-network/timeout/size tests,
  cache eviction/generation tests, license check (`cargo deny`).

### Slice D — Editor and sync

- Port model and editor, remove craft dependencies, use Crisol theme and style.
- Add find/replace, goto, wrap, line numbers, large mode, Markdown list/table helpers, and
  editor/preview scroll sync.
- Acceptance: 10k-line/50 MB fixtures, scroll-end stability, split-sync stress, large-mode
  fallback.

### Slice E — Separate document viewers

- PDF, image lightbox, and video are independent `ViewerPlugin`s, not part of the
  Markdown crate.
- Video stays blocked until the MPL-2.0 audio policy and codec security review are
  accepted.

## 7. Dependency and licensing notes

Portable and already compatible with Crisol's allow-list:

- `pulldown-cmark` (MIT), `syntect` (MIT), `two-face` (MIT/Apache), `image` (MIT/Apache),
  `resvg`/`usvg` (MIT/Apache), `jxl-oxide` (MIT/Apache), `hayro` (MIT/Apache),
  `merman` (MIT/Apache), `ratex-*` (MIT), `ropey` (MIT), `encoding_rs` (MIT/Apache).

Not portable without a policy change:

- `symphonia-*` audio decoders are MPL-2.0. Crisol's `deny.toml` does not allow MPL-2.0.
  Keep video/audio out of the first extension or add a documented, reviewed exception.
- MD View's `craft-*` git dependencies and egui fork are not in Crisol. Do not add a
  second egui; port to crates.io egui 0.37 and `crisol-ui-kit`.
- MD View's `deny.toml` allows MPL-2.0 and several extra licenses; Crisol's policy is
  narrower.

The dependency surface should stay optional:

```toml
[features]
default = ["preview"]
preview = ["dep:pulldown-cmark", "dep:crisol-ui-kit"]
syntax = ["dep:syntect", "dep:two-face"]
images = ["dep:image", "dep:resvg", "dep:usvg"]
math = ["dep:ratex-parser", "dep:ratex-layout", "dep:ratex-svg"]
mermaid = ["dep:merman", "dep:resvg"]
remote-images = ["dep:ureq", "dep:blake3"]
editor = ["dep:ropey", "dep:encoding_rs"]
```

## 8. Reusable fixtures and tests

Copy only behaviour, not generated output:

- `examples/v1-workspace/level1/level2/level3/level4/level5/showcase.md` as the parity
  fixture.
- `crates/mdview-markdown/tests/parser.rs` and `fuzz.rs` as parser regression seeds.
- `crates/mdview-render/tests/github_parity.md` for code/table/list parity.
- `crates/mdview-render/tests/fixtures/*` and `media/` fixtures where licenses allow.
- `crates/mdview-editor/tests/large.rs` and `scroll_end.rs` for the editor slice.
- `crates/mdview-media/tests/hostile.rs` for the media security slice.

Do not copy snapshots blindly: regenerate against Crisol's theme tokens and font stack.

## 9. First implementation step

Start with Slice A only:

1. Add `crisol-markdown` by copying `mdview-markdown` and changing only the crate name,
   lints, and dependency path.
2. Add the `ViewerPlugin` contract to `crisol-viewer` and make the existing built-ins use
   it without changing their output.
3. Add `crisol-md` with the GFM renderer and a `MarkdownPlugin`; register it behind a
   `markdown` feature.
4. Prove it with the MD View showcase fixture, parser tests, link tests, and a headless
   light/dark render snapshot.

Do not start with the editor, PDF, video, or remote media. Those are separate slices with
separate security and licensing gates.
