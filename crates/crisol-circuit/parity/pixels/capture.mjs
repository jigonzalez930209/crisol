// Pixel oracle: screenshots of the reference editor in headless Chrome, driven over the
// DevTools protocol so each capture waits until the page reports it is settled.
//
// Usage: node crates/crisol-circuit/parity/pixels/capture.mjs <velo-circuit checkout with node_modules> <font dir>
// Output: crates/crisol-circuit/tests/fixtures/pixels/<scenario>.png
//
// The font directory holds the Inter and Fira Code TTFs the reference demo loads from
// Google Fonts (the same files the crate bundles).

import { createServer } from 'node:http';
import { readFileSync, writeFileSync, mkdirSync, existsSync, mkdtempSync } from 'node:fs';
import { resolve, dirname, extname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';
import { tmpdir } from 'node:os';

const here = dirname(fileURLToPath(import.meta.url));
const [root, fontDir, only] = process.argv.slice(2);
if (!root || !fontDir) {
  console.error('usage: node capture.mjs <velo-circuit> <font dir> [scenario]');
  process.exit(2);
}
const scenarios = JSON.parse(readFileSync(resolve(here, 'scenarios.json'), 'utf8'))
  .filter((s) => !only || s.name === only);
// The reference's `dist/` keeps bare CodeMirror imports: bundle the sources for the browser.
const esbuild = [join(root, 'node_modules/.bin/esbuild'), join(root, 'node_modules/.pnpm/node_modules/.bin/esbuild')]
  .find((p) => existsSync(p));
if (!esbuild) throw new Error('esbuild not found under node_modules (run pnpm install in the reference checkout)');
const bundle = join(mkdtempSync(join(tmpdir(), 'crisol-circuit-bundle-')), 'index.js');
await new Promise((ok, fail) => {
  const child = spawn(esbuild, [
    join(root, 'src/core/index.ts'), '--bundle', '--format=esm', `--outfile=${bundle}`, '--log-level=warning',
  ], { stdio: 'inherit' });
  child.on('exit', (code) => (code === 0 ? ok() : fail(new Error(`esbuild exited with ${code}`))));
});
const types = { '.html': 'text/html', '.js': 'text/javascript', '.ttf': 'font/ttf', '.map': 'application/json' };
const server = createServer((req, res) => {
  const path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  let file;
  if (path === '/page.html') file = resolve(here, 'page.html');
  else if (path === '/velo-circuit.js') file = bundle;
  else if (path.startsWith('/fonts/')) file = join(fontDir, path.slice(7));
  if (!file || !existsSync(file)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream' });
  res.end(readFileSync(file));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const port = server.address().port;
const out = resolve(here, '../../tests/fixtures/pixels');
mkdirSync(out, { recursive: true });

const chrome = spawn(process.env.CHROME ?? 'google-chrome', [
  '--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1',
  '--font-render-hinting=none', '--disable-lcd-text', '--force-color-profile=srgb',
  '--remote-debugging-port=0', `--user-data-dir=${mkdtempSync(join(tmpdir(), 'crisol-circuit-chrome-'))}`,
  'about:blank',
], { stdio: ['ignore', 'ignore', 'pipe'] });
const wsUrl = await new Promise((ok) => {
  let buf = '';
  chrome.stderr.on('data', (d) => {
    buf += d;
    const m = buf.match(/DevTools listening on (ws:\S+)/);
    if (m) ok(m[1]);
  });
});
const ws = new WebSocket(wsUrl);
await new Promise((r) => ws.addEventListener('open', r));
let nextId = 0;
const pending = new Map();
ws.addEventListener('message', (e) => {
  const msg = JSON.parse(e.data);
  if (msg.method === 'Runtime.exceptionThrown') console.error('page error:', JSON.stringify(msg.params.exceptionDetails).slice(0, 800));
  if (msg.method === 'Runtime.consoleAPICalled' && msg.params.type === 'error') console.error('console error:', JSON.stringify(msg.params.args).slice(0, 800));
  if (msg.id && pending.has(msg.id)) {
    const { ok, fail } = pending.get(msg.id);
    pending.delete(msg.id);
    msg.error ? fail(new Error(JSON.stringify(msg.error))) : ok(msg.result);
  }
});
const send = (method, params = {}, sessionId) => new Promise((ok, fail) => {
  const id = ++nextId;
  pending.set(id, { ok, fail });
  ws.send(JSON.stringify({ id, method, params, sessionId }));
});
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

for (const s of scenarios) {
  const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
  const { sessionId } = await send('Target.attachToTarget', { targetId, flatten: true });
  await send('Emulation.setDeviceMetricsOverride', { width: s.width, height: s.height, deviceScaleFactor: 1, mobile: false }, sessionId);
  await send('Page.enable', {}, sessionId);
  await send('Runtime.enable', {}, sessionId);
  const url = `http://127.0.0.1:${port}/page.html#${encodeURIComponent(JSON.stringify(s))}`;
  await send('Page.navigate', { url }, sessionId);
  let ready = false;
  for (let i = 0; i < 200 && !ready; i++) {
    await sleep(50);
    const { result } = await send('Runtime.evaluate', { expression: 'document.title' }, sessionId);
    ready = result.value === 'ready';
  }
  if (!ready) throw new Error(`${s.name}: page never became ready`);
  const { data } = await send('Page.captureScreenshot', { format: 'png' }, sessionId);
  writeFileSync(resolve(out, `${s.name}.png`), Buffer.from(data, 'base64'));
  await send('Target.closeTarget', { targetId });
  console.log('captured', s.name);
}
ws.close();
chrome.kill();
server.close();
