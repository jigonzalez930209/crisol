// Golden generator for crisol-circuit parity tests.
//
// Runs the reference TypeScript library (velo-circuit) over a fixed corpus plus a seeded
// random corpus and writes the results the Rust port must reproduce byte for byte.
//
// Usage (from the repository root):
//   git clone https://github.com/velosci/velo-circuit.git /path/to/velo-circuit
//   (cd /path/to/velo-circuit && pnpm install && pnpm build)
//   node crates/crisol-circuit/parity/generate.mjs /path/to/velo-circuit
//
// Output: crates/crisol-circuit/tests/fixtures/parity.json.gz

import { writeFileSync, readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { resolve, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = process.argv[2];
if (!root) {
  console.error('usage: node generate.mjs <velo-circuit checkout with dist/>');
  process.exit(2);
}
const dist = (p) => pathToFileURL(resolve(root, 'dist/core', p)).href;

const bridge = await import(dist('parser-bridge/index.js'));
const editorValidate = await import(dist('parser-bridge/editor-validate.js'));
const physical = await import(dist('parser-bridge/physical.js'));
const layout = await import(dist('layout/index.js'));
const render = await import(dist('render-svg/index.js'));
const exportMod = await import(dist('editor/circuit-export.js'));
const exportUtils = await import(dist('editor/export-utils.js'));
const persistence = await import(dist('domain/persistence.js'));
const validation = await import(dist('domain/validation.js'));
const pkg = JSON.parse(readFileSync(resolve(root, 'package.json'), 'utf8'));

// ---------------------------------------------------------------------------------------
// Corpus

const curated = [
  'R0', 'R0-C1', 'R0-C1-L2', 'p(R0,C1)', 'R0-p(R1,C1)', 'R0-p(R1,C1)-Wo2',
  'R0-p(R1,C1)-p(R2,Q2)-L3', 'R0-p(Ws1,Wo2)-G3', 'R0-p(Q1,R2-Pdw3)', 'p(R0,p(C1,Q2))',
  'p(R0,p(C1,p(Q2,Wo3)))', 'R0{50}', 'R0[50]', 'Q0{5e-5,0.8}', 'CC0{10,1e-3,0.2}',
  'HN0{10,1e-3,0.8,1.5}', 'R0{50}-Q1{5e-5,0.8}', 'R0{50}-CC1{50,1e-3,0.8}',
  'R0-HN1{50,1e-3,0.8,0.9}', 'R0{10}-p(R1{100},C1{1e-5})', 'Pdw0', 'Pdw3', 'G0',
  'Pdw0[1e-10,1e-11,0.5]', 'Pdw0[1e-10,1e-11,0.6,4.2e-4]', 'Pdw0[1e-10,1e-11,1.2,4.2e-4]',
  'R0{100}-C1{1e-5}', 'R0{10}-p(R1{100},C1{1e-5})-Wo2{0.05,0.1}',
  'R0{10}-p(R1{100},C1{1e-5})-Ws2{0.01,0.5}', 'R0{10}-p(R1{50},p(R2{100},C1{1e-6}))',
  'R0{50}-p(R1{200},Q1{5e-5,0.82})', 'R0{5}-p(R1{30},C1{1e-5})-p(R2{20},Q2{5e-4,0.82})-L3{1e-3}',
  'R0{10}-p(R1{100},C1{1e-5})-W1{0.05}', 'R0-W1-Ws2-Wo3-G4-Pdw5-CC6-HN7-L8-Q9-C10',
  'p(R0,C1,L2,Q3)', 'p(R0-C1,L2-Q3-W4,G5)', 'R0-p(R1-p(R2,C2),C1)-p(Wo3,Ws4,G5)',
  'p(p(R0,C1),p(R2,C3))', 'p(p(p(R0,C1),C2),C3)-R4', '  R0 - C1  ', '\tR0-\np(R1 , C1)\n',
  'R007', 'R0{,5}', 'Q0{5e-5,}', 'Q0{,}', 'Q0{}', 'R0{1,2,3}', 'R0{+5}', 'R0{.5}',
  'R0{5.}', 'R0{1E3}', 'R0{1e+3}', 'R0{12344.5}', 'R0{99999.5}', 'R0{0.00099999}',
  'R0{1e21}', 'R0{1e-7}', 'R0{0}', 'R0{1e400}', 'R0{123456789}', 'R0{0.001}', 'R0{9999.9}',
  'R0-R0', 'R0-C0-R0-R0', 'L0-p(W1,L2)', 'p(Wo0,L1)', 'C0-L1', 'C0', 'Q0-p(C1,L2)',
  'W0-Ws1', 'R0{-5}', 'R0{0}-C1{-1}', 'Q0{1,1.5}', 'CC0{1,1,0.2}', 'HN0{1,1,0.5,2}',
  // error inputs
  '', '   ', 'R', 'R0-', 'R0-X1', 'INVALID-X99', 'p(R0)', 'p(R0,)', 'p(,R0)', 'p(R0,C1',
  'R0)', 'R0,C1', 'Q1{', 'Q1{5', 'Q1{5,0.8', 'R0{5]', 'R0[5}', 'R0{a}', 'R0 C1',
  'p(R0,C1)p(R2,C3)', 'p()', '()', 'R0--C1', '-R0', 'R0{5}{6}', 'pR0', 'P(R0,C1)',
  'r0', 'R0-p(R1,C1', 'R0-p(R1,C1))', 'Rx', '5', 'e5', 'R0{e5}', 'R0{1e}', 'Wq0',
  'R0-é1', 'R0 -C1', '﻿R0', 'R0\u0085', 'R0-C1 ', 'R99999999999',
];

let seed = 0x5eed1234;
function rand() {
  // xorshift32, deterministic across runs.
  seed ^= seed << 13; seed >>>= 0;
  seed ^= seed >>> 17;
  seed ^= seed << 5; seed >>>= 0;
  return seed / 0x100000000;
}
const pick = (a) => a[Math.floor(rand() * a.length)];
const CODES = ['R', 'C', 'L', 'Q', 'W', 'Ws', 'Wo', 'G', 'Pdw', 'CC', 'HN'];
const NPARAMS = { R: 1, C: 1, L: 1, Q: 2, W: 1, Ws: 2, Wo: 2, G: 2, Pdw: 4, CC: 3, HN: 4 };
const VALUES = [
  '50', '1e-5', '5e-5', '0.82', '12344.5', '99999.5', '1.23456789e-7', '0.001', '0.0009999',
  '1e4', '123456789', '0', '1e21', '1e-7', '2.5e300', '0.5', '1', '100', '3.14159', '1e-12',
  '0.3', '0.9', '42', '7e-3', '1.5', '10000', '9999.99', '6.02e23', '1e-3', '0.25',
];

function randomElement(ids) {
  const code = pick(CODES);
  const id = rand() < 0.1 ? Math.floor(rand() * 3) : ids.next++;
  let s = `${code}${id}`;
  const r = rand();
  if (r < 0.45) {
    const n = rand() < 0.85 ? NPARAMS[code] : Math.floor(rand() * 5);
    const vals = [];
    for (let i = 0; i < n; i++) vals.push(rand() < 0.08 ? '' : pick(VALUES));
    s += rand() < 0.85 ? `{${vals.join(',')}}` : `[${vals.join(',')}]`;
  }
  return s;
}

function randomCircuit(depth, ids) {
  const n = 1 + Math.floor(rand() * (depth > 2 ? 2 : 4));
  const parts = [];
  for (let i = 0; i < n; i++) {
    if (depth < 3 && rand() < 0.3) {
      const branches = 2 + Math.floor(rand() * 2);
      const inner = [];
      for (let b = 0; b < branches; b++) inner.push(randomCircuit(depth + 1, ids));
      parts.push(`p(${inner.join(',')})`);
    } else {
      parts.push(randomElement(ids));
    }
  }
  return parts.join('-');
}

function mutate(s) {
  const chars = '-,(){}[]pR0C1 e.';
  const i = Math.floor(rand() * (s.length + 1));
  const op = rand();
  if (op < 0.4) return s.slice(0, i) + s.slice(i + 1);
  if (op < 0.8) return s.slice(0, i) + pick(chars.split('')) + s.slice(i);
  return s.slice(0, i) + pick(chars.split('')) + s.slice(i + 1);
}

const random = [];
for (let k = 0; k < 260; k++) {
  const c = randomCircuit(0, { next: 0 });
  random.push(c);
  if (k % 3 === 0) random.push(mutate(c));
}

// ---------------------------------------------------------------------------------------
// Helpers

/** FNV-1a 64 over UTF-8, as lowercase hex (the Rust tests compute the same). */
function fnv(text) {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(text, 'utf8')) {
    h ^= BigInt(b);
    h = (h * 0x100000001b3n) & 0xffffffffffffffffn;
  }
  return h.toString(16).padStart(16, '0');
}

function isError(r) {
  return r && typeof r === 'object' && 'type' in r && (r.type === 'lex' || r.type === 'parse');
}

/** JSON.stringify drops NaN to null; keep the distinction for the Rust side. */
function enc(v) {
  return JSON.parse(JSON.stringify(v, (_k, x) => {
    if (typeof x === 'number' && !Number.isFinite(x)) return { $num: String(x) };
    if (x instanceof Map) return [...x.values()];
    if (x instanceof Set) return [...x];
    return x;
  }));
}

/** Compact graph encoding: element nodes name their element, junctions say so. */
function graphJson(graph) {
  const ref = (c) => (c.type === 'element' ? `${c.kind}${c.id}@${c.paramOffset}` : `${c.type}/${c.children.length}`);
  return enc({
    nodes: [...graph.nodes.values()].map((n) => [n.nodeId, ref(n.circuitNode), n.visualX, n.visualY, n.width, n.height,
      n.ports.map((p) => [p.id, p.side, p.x, p.y])]),
    connections: graph.connections.map((c) => [c.id, c.fromNodeId, c.fromPortId, c.toNodeId, c.toPortId]),
    rootNodeId: graph.rootNodeId,
  });
}

function stripDiagIds(list) {
  return list.map(({ id: _id, ...rest }) => rest);
}

const svgVariants = (dsl) => ({
  renderDslToSvg: render.renderDslToSvg(dsl),
  renderDslToSvgPreview: render.renderDslToSvg(dsl, { preview: true }),
  renderDslToSvgPreviewParams: render.renderDslToSvg(dsl, { preview: true, showParams: true, connectionStyle: 'orthogonal' }),
  renderDslToSvgNoLabels: render.renderDslToSvg(dsl, { showLabels: false, width: 640, height: 'auto' }),
  previewLight: render.renderDslPreviewSvg(dsl),
  previewDarkBicolor: render.renderDslPreviewSvg(dsl, { themeMode: 'dark', colorMode: 'bicolor', showParams: true }),
  previewOrthogonal: render.renderDslPreviewSvg(dsl, { connectionStyle: 'orthogonal', width: 320, height: 200, showLabels: false }),
  downloadSvg: exportMod.buildDownloadCircuitSvg(dsl),
  downloadSvgDarkTopo: exportMod.buildDownloadCircuitSvg(dsl, { themeMode: 'dark', showParams: false }),
});

function caseFor(dsl, full) {
  const out = { dsl };
  const tokens = bridge.tokenize(dsl.trim());
  out.tokenize = enc(tokens);
  const parsed = bridge.parseBoukamp(dsl);
  out.parse = enc(parsed);
  out.lint = enc(editorValidate.lintDslDocument(dsl));
  out.sanitize = {
    svg: exportUtils.sanitizeDslFilename(dsl, 'svg'),
    dsl: exportUtils.sanitizeDslFilename(dsl, '.txt'),
  };
  const adapter = bridge.createAdapter();
  const adapted = adapter.parse(dsl);
  out.adapter = enc('error' in adapted
    ? { error: adapted.error, diagnostics: adapted.diagnostics }
    : { diagnostics: adapted.diagnostics, editorDiagnostics: stripDiagIds(adapted.editorDiagnostics) });

  if (!isError(parsed)) {
    const ast = parsed;
    out.serialize = {
      plain: bridge.serialize(ast),
      params: bridge.serialize(ast, { showParams: true }),
      bracket: bridge.serialize(ast, { showParams: true, paramFormat: 'bracket' }),
    };
    out.validate = {
      full: enc(bridge.validate(ast)),
      strict: enc(bridge.validate(ast, { strict: true })),
      editor: enc(bridge.validate(ast, { mode: 'editor' })),
      adapter: enc(adapter.validate(ast)),
      strictAdapter: enc(bridge.createAdapter({ strict: true }).validate(ast)),
      applyStrict: enc(bridge.applyStrictMode(bridge.validate(ast))),
    };
    const registry = bridge.ElementRegistry.fromCircuit(ast);
    out.registry = enc({
      entries: registry.entriesList(),
      total: registry.totalParams(),
      names: registry.paramNames(),
      flat: registry.flatParamVector(ast),
      count: bridge.parameterCount(ast),
    });
    const ext = Array.from({ length: registry.totalParams() }, (_, i) => (i % 3 === 0 ? NaN : i + 0.5));
    out.resolve = enc({
      none: bridge.resolveCircuitParams(ast),
      external: bridge.resolveCircuitParams(ast, { external: ext }),
    });
    const built = bridge.buildAstDiagnostics(ast);
    out.diagnostics = enc({ ...built, diagnostics: stripDiagIds(built.diagnostics) });
    out.invalidIds = enc([...render.collectInvalidElementIds(ast)].sort());
    const graph = layout.buildLayout(ast);
    out.layout = graphJson(graph);
    out.layoutCustom = graphJson(layout.buildLayout(ast, { horizontalSpacing: 37, verticalSpacing: 11.5, elementWidth: 64, elementHeight: 30, padding: 7 }));
    out.bounds = enc(layout.computeBounds(graph));
    out.json = persistence.circuitToJson(ast);
    out.jsonPretty = full ? persistence.circuitToJson(ast, true) : null;
    const variants = svgVariants(dsl);
    out.svg = full ? variants : Object.fromEntries(Object.entries(variants).map(([k, v]) => [k, fnv(v)]));
    out.svgHashed = !full;
    const maybe = (text) => (full ? text : fnv(text));
    out.renderCircuit = maybe(render.renderCircuit(graph, { panX: 0, panY: 0, zoom: 1, width: 800, height: 600 }, {
        selectedNodeIds: new Set(['node-1']),
        invalidElementIds: render.collectInvalidElementIds(ast),
        showParams: true,
      }));
    out.renderEx = maybe(render.renderCircuitEx(graph, { panX: 0, panY: 0, zoom: 1, width: 800, height: 600 }, {
        width: 800, height: 600, themeMode: 'dark', showHandles: true,
        selectedNodeIds: new Set(['node-1']), focusedNodeId: 'node-2',
        overlays: [{ type: 'error', nodeId: 'node-1', x: 1, y: 2.5, width: 80, height: 40 },
          { type: 'focus', nodeId: 'node-2', x: 3, y: 4, width: 5, height: 6 }],
      }));
    out.exportStyles = maybe(
      render.exportSvgWithStyles(render.renderDslToSvg(dsl), render.DEFAULT_THEME, { themeMode: 'light' }));
  }
  return out;
}

// Number formatting probes (the renderer prints every number with JS semantics).
const numberProbes = [
  0, -0, 1, -1, 0.1, 0.2 + 0.1, 12 * 0.65, 12 * 0.7, 1e21, 1e-7, 123e-20, 1 / 3, 2 / 3, 1e20,
  123456789012345680000, 0.000001, 0.0000001, 5e-324, 1.7976931348623157e308, NaN, Infinity,
  -Infinity, 100, 1.5, -2.25, 4.35, 0.000123, 9007199254740993, 1e100, 255 / 7,
];
const expProbes = [
  12344.5, 99999.5, 1e4, 1.23456789e-7, 0.0009999, 123456789, 6.02e23, 1e21, 2.5e300, 1e-12,
  -12344.5, 99995, 99994.99999, 1.00005e5, 0.00012345, 0.000123455, 5e-324, 1.7976931348623157e308,
];

const cases = [];
// Full SVG text for a few representative circuits keeps failures readable; the rest
// compare by hash.
const FULL = new Set(['R0', 'R0-p(R1,C1)-Wo2', 'R0-W1-Ws2-Wo3-G4-Pdw5-CC6-HN7-L8-Q9-C10',
  'p(R0-C1,L2-Q3-W4,G5)', 'R0{5}-p(R1{30},C1{1e-5})-p(R2{20},Q2{5e-4,0.82})-L3{1e-3}',
  'p(p(p(R0,C1),C2),C3)-R4', 'Pdw0[1e-10,1e-11,0.5]', 'R0{12344.5}', 'HN0{10,1e-3,0.8,1.5}',
  'R0-R0']);
for (const dsl of curated) cases.push(caseFor(dsl, FULL.has(dsl)));
for (const dsl of random) cases.push(caseFor(dsl, false));

const extras = {
  version: pkg.version,
  numbers: numberProbes.map((v) => ({ value: enc(v), text: String(v) })),
  exponentials: expProbes.map((v) => ({ value: v, text: v.toExponential(4) })),
  physical: enc(['R', 'C', 'L', 'Q', 'W', 'Ws', 'Wo', 'G', 'Pdw', 'CC', 'HN', 'X'].map((k) => ({
    kind: k,
    bounds: physical.elementKindPhysicalBounds(k),
    samples: [
      [1], [0], [-1], [NaN], [1, 0.5], [1, 1], [1, 1.5], [1, 0], [1, 1, 0.5, 1], [1, 1, 1, 1],
      [1e-10, 1e-11, 0.5, 4e-4], [1, 1, 0.3], [1, 1, 0.2], [1, 1, 0.5, 0], [1, 1, 0.5, 1.1],
    ].map((p) => ({ params: p, reason: physical.invalidParameterReason(k, p) })),
  }))),
  formatIssue: [
    validation.formatIssue({ type: 'error', kind: 'duplicate-id', message: 'dup', path: 'root.series[0]' }),
    validation.formatIssue({ type: 'warning', kind: 'no-dc-path', message: 'w' }),
  ],
  themes: enc({ light: render.getTheme('light'), dark: render.getTheme('dark'), default: render.DEFAULT_THEME }),
  themeCss: {
    editorDark: render.buildThemeCSS(render.getTheme('dark')),
    editorLightBicolor: render.buildThemeCSS(render.getTheme('light'), { colorMode: 'bicolor', themeMode: 'light' }),
    preview: render.buildPreviewThemeCSS(render.getTheme('light'), { themeMode: 'light' }),
    strokes: render.buildElementStrokeCSS('light', '.x'),
  },
  symbols: Object.fromEntries(CODES.concat(['X']).map((k) => [k, render.buildSvgElementSymbol(k, render.DEFAULT_THEME)])),
  parallelSymbol: render.buildParallelSymbol(render.DEFAULT_THEME),
  seriesSymbol: render.buildSeriesSymbol(render.DEFAULT_THEME),
  junctionDot: render.buildJunctionDot(1.5, 2, render.DEFAULT_THEME),
  infiniteGrid: [
    render.buildInfiniteGridLayer(800, 600, 0, 0, 1, render.getTheme('light')),
    render.buildInfiniteGridLayer(640, 480, -33.5, 17.25, 1.7, render.getTheme('dark'), { step: 25 }),
    render.buildInfiniteGridLayer(300, 200, 120, -80, 0.35, render.DEFAULT_THEME, { step: 10, margin: 5 }),
  ],
  editorShell: render.buildEditorSvgShell(800, 600, render.getTheme('dark')),
  zoomLabels: [0.1, 0.333, 1, 1.005, 2.5, 4.999].map((z) => render.getZoomLevelLabel(z)),
  viewport: (() => {
    const c = render.createViewportController({ panX: 0, panY: 0, zoom: 1, width: 800, height: 600 });
    const steps = [];
    steps.push(c.pan(10, -5));
    steps.push(c.zoom(1.1, 400, 300));
    steps.push(c.zoom(100, 10, 10));
    steps.push(c.zoom(0.0001, 0, 0));
    steps.push(c.zoomToFit({ width: 400, height: 120, minX: 20, minY: 20 }, 800, 600));
    steps.push(c.zoomToFit({ width: 10, height: 10, minX: 0, minY: 0 }, 800, 600, 10));
    steps.push(c.centerOn(100, 50));
    steps.push(c.resize(1024, 768));
    steps.push(c.reset());
    return steps;
  })(),
  fromJson: enc([
    persistence.circuitFromJson('{"version":1,"dsl":"R0","ast":{"type":"series","children":[{"type":"element","kind":"R","id":3,"paramOffset":0},{"type":"parallel","children":[{"type":"element","kind":"C"}]}]}}'),
    persistence.circuitFromJson('not json'),
    persistence.circuitFromJson('{"version":1}'),
  ]),
};

const outPath = resolve(here, '../tests/fixtures/parity.json.gz');
writeFileSync(outPath, gzipSync(JSON.stringify({ extras, cases }) + '\n', { level: 9, mtime: 0 }));
console.log(`wrote ${cases.length} cases (velo-circuit ${pkg.version}) to ${outPath}`);
