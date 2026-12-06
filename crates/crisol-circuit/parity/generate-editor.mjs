// Golden generator for the editor state machine (store, commands, events).
//
// Usage: node crates/crisol-circuit/parity/generate-editor.mjs /path/to/velo-circuit
// Output: crates/crisol-circuit/tests/fixtures/editor.json.gz

import { writeFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { resolve, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const root = process.argv[2];
if (!root) {
  console.error('usage: node generate-editor.mjs <velo-circuit checkout with dist/>');
  process.exit(2);
}
const dist = (p) => pathToFileURL(resolve(root, 'dist/core', p)).href;
const { createEditor } = await import(dist('editor/core.js'));
const { serialize } = await import(dist('parser-bridge/serializer.js'));

let seed = 0xc1c0175;
function rand() {
  seed ^= seed << 13; seed >>>= 0;
  seed ^= seed >>> 17;
  seed ^= seed << 5; seed >>>= 0;
  return seed / 0x100000000;
}
const pick = (a) => a[Math.floor(rand() * a.length)];
const KINDS = ['R', 'C', 'L', 'Q', 'W', 'Ws', 'Wo', 'G', 'Pdw', 'CC', 'HN'];
const DSLS = [
  'R0', 'R0-C1', 'R0-p(R1,C1)', 'R0-p(R1,C1)-Wo2', 'p(R0,C1,L2)', 'R0{10}-p(R1{100},C1{1e-5})-Wo2{0.05,0.1}',
  'R0-p(R1-p(R2,C2),C1)-p(Wo3,Ws4,G5)', 'Q0{5e-5,0.8}', 'p(p(R0,C1),p(R2,C3))', 'R0-R0', 'CC0{10,1e-3,0.2}',
  'R0-', 'p(R0)', 'X1', '', 'Pdw0[1e-10,1e-11,0.5]', 'HN0{10,1e-3,0.8,0.9}-L1',
];
const VALUES = [1, 50, 0.5, 1e-5, -1, 0, 1.5, 0.82, 1e4, NaN, 0.3, 2];

function fnv(text) {
  let h = 0xcbf29ce484222325n;
  for (const b of Buffer.from(text, 'utf8')) {
    h ^= BigInt(b);
    h = (h * 0x100000001b3n) & 0xffffffffffffffffn;
  }
  return h.toString(16).padStart(16, '0');
}

function enc(v) {
  if (v === undefined) return null;
  return JSON.parse(JSON.stringify(v, (_k, x) => {
    if (typeof x === 'number' && !Number.isFinite(x)) return { $num: String(x) };
    if (x instanceof Set) return [...x];
    return x;
  }));
}

function stripIds(v) {
  if (v && Array.isArray(v.diagnostics)) {
    return { ...v, diagnostics: v.diagnostics.map(({ id: _id, ...rest }) => rest) };
  }
  return v;
}

function encodeEvent(event) {
  const { type, payload } = event;
  switch (type) {
    case 'render': return { type, payload: fnv(payload ?? '') };
    case 'mount': return { type, payload: null };
    case 'command': return { type, payload: payload.type };
    case 'viewport-changed': {
      const { panX, panY, zoom, width, height } = payload;
      return { type, payload: enc({ panX, panY, zoom, width, height }) };
    }
    case 'validation': return { type, payload: enc(stripIds(payload)) };
    default: return { type, payload: enc(payload) };
  }
}

function snapshot(editor) {
  const doc = editor.getDocument();
  const ids = editor.getElementIds();
  return {
    value: editor.getValue(),
    valueParams: serialize(doc.ast, { showParams: true }),
    ast: enc(doc.ast),
    past: doc.history.past.length,
    future: doc.history.future.length,
    pastAsts: doc.history.past.map((e) => serialize(e.ast, { showParams: true })),
    futureAsts: doc.history.future.map((e) => serialize(e.ast, { showParams: true })),
    selection: enc(doc.selection),
    viewport: enc({ panX: doc.viewport.panX, panY: doc.viewport.panY, zoom: doc.viewport.zoom, width: doc.viewport.width, height: doc.viewport.height }),
    selectedId: editor.getSelectedId(),
    insertMode: editor.getInsertMode(),
    ids,
    contexts: ids.map((id) => enc(editor.getContext(id))),
    validation: enc(stripIds(editor.getValidation())),
    strict: editor.getStrict(),
    viewMode: editor.getViewMode(),
    showParams: editor.getShowParams(),
    gridRows: enc(editor.getGridRows()),
    render: fnv(editor.render()),
  };
}

function randomOp(editor) {
  const ids = editor.getElementIds();
  const target = () => (rand() < 0.9 && ids.length ? pick(ids) : 'X9');
  const r = rand();
  const ops = [
    () => ({ op: 'setValue', args: [pick(DSLS)] }),
    () => ({ op: 'insertElement', args: [pick(KINDS), pick([null, 'series', 'parallel'])] }),
    () => ({ op: 'insertElement', args: [pick(KINDS), null] }),
    () => ({ op: 'deleteElement', args: [target()] }),
    () => ({ op: 'wrapInParallel', args: [target(), pick(KINDS)] }),
    () => ({ op: 'wrapInSeries', args: [target(), pick(KINDS), rand() < 0.5] }),
    () => ({ op: 'insertRelative', args: [target(), pick(KINDS), pick(['before', 'after', 'parallel'])] }),
    () => ({ op: 'moveLeft', args: [target()] }),
    () => ({ op: 'moveRight', args: [target()] }),
    () => ({ op: 'changeElementKind', args: [target(), pick(KINDS)] }),
    () => ({ op: 'select', args: [target()] }),
    () => ({ op: 'deselect', args: [] }),
    () => ({ op: 'undo', args: [] }),
    () => ({ op: 'undo', args: [] }),
    () => ({ op: 'redo', args: [] }),
    () => ({ op: 'setShowParams', args: [rand() < 0.5] }),
    () => ({ op: 'updateParams', args: [target(), Array.from({ length: Math.floor(rand() * 5) }, () => pick(VALUES))] }),
    () => ({ op: 'setStrict', args: [rand() < 0.5] }),
    () => ({ op: 'setInsertMode', args: [pick(['series', 'parallel'])] }),
    () => ({ op: 'setViewMode', args: [pick(['grid', 'circuit', 'circuit'])] }),
    () => ({ op: 'setGridRows', args: [[{ id: 'a', dsl: pick(DSLS) }, { id: 'b', dsl: 'R0' }]] }),
    () => ({ op: 'dispatch', args: [{ type: 'set-selection', selectedIds: ['node-1', 'node-3', 'node-1'] }] }),
    () => ({ op: 'dispatch', args: [{ type: 'set-selection', selectedIds: [] }] }),
    () => ({ op: 'dispatch', args: [{ type: 'viewport-change', panX: 5, panY: -3, zoom: 1.5, width: 640, height: rand() < 0.5 ? 480 : 0 }] }),
    () => ({ op: 'dispatch', args: [{ type: 'insert-element', kind: pick(KINDS), elementId: 7, paramOffset: 0, parentId: rand() < 0.2 ? 'x' : null, position: pick([-1, 0, 1, 5]) }] }),
    () => ({ op: 'dispatch', args: [{ type: 'delete-node', nodeId: target() }] }),
    () => ({ op: 'dispatch', args: [{ type: 'move-node', nodeId: 'node-1', deltaX: 1, deltaY: 2 }] }),
  ];
  return pick(ops)(r);
}

function apply(editor, step) {
  if (step.op === 'dispatch') {
    editor.dispatch({ id: 'cmd', timestamp: 0, description: '', ...step.args[0] });
    return;
  }
  const args = step.args.map((a) => (a === null ? undefined : a));
  editor[step.op](...args);
}

const scripts = [];
for (let s = 0; s < 120; s++) {
  const createdStrict = rand() < 0.2;
  const editor = createEditor(createdStrict ? { strict: { strict: true } } : undefined);
  const events = [];
  for (const type of ['mount', 'ast-changed', 'selection-changed', 'viewport-changed', 'render', 'command', 'error', 'validation']) {
    editor.on(type, (event) => events.push(encodeEvent(event)));
  }
  const mount = {
    initialDsl: rand() < 0.8 ? pick(DSLS) : undefined,
    strict: rand() < 0.3 ? rand() < 0.5 : undefined,
    viewMode: rand() < 0.1 ? 'grid' : undefined,
    width: rand() < 0.3 ? 1024 : undefined,
    height: rand() < 0.2 ? 300 : undefined,
    initialGridRows: rand() < 0.1 ? [{ id: 'r', dsl: 'R0-C1' }] : undefined,
  };
  editor.mount({ dataset: {} }, mount);
  const steps = [{ op: 'mount', args: [enc(mount)], events: events.splice(0), state: snapshot(editor) }];
  for (let k = 0; k < 30; k++) {
    const step = randomOp(editor);
    apply(editor, step);
    steps.push({ ...step, args: enc(step.args), events: events.splice(0), state: snapshot(editor) });
  }
  scripts.push({ createdStrict, steps });
}

const outPath = resolve(here, '../tests/fixtures/editor.json.gz');
writeFileSync(outPath, gzipSync(JSON.stringify({ scripts }) + '\n', { level: 9, mtime: 0 }));
console.log(`wrote ${scripts.length} editor scripts to ${outPath}`);
