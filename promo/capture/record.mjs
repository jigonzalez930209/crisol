// Records a crisol WASM demo scene with a scripted cursor, GPU-rendered, at 2x scale.
// usage: node record.mjs <url> <out.mp4> <script.mjs> [seconds-cap]
import puppeteer from 'puppeteer-core';
import { spawn } from 'node:child_process';

const [url, out, scriptPath] = process.argv.slice(2);
const { default: run } = await import(new URL(scriptPath, 'file://' + process.cwd() + '/').href);
const W = +(process.env.VW||960), H = +(process.env.VH||540), DSF = 2560 / W, FPS = 30;

const browser = await puppeteer.launch({
  executablePath: '/usr/bin/google-chrome', headless: true,
  args: ['--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=gl-egl', '--hide-scrollbars',
         `--force-device-scale-factor=${2560/W}`, `--window-size=${W},${H}`],
});
const page = await browser.newPage();
await page.setViewport({ width: W, height: H, deviceScaleFactor: DSF });
await page.goto(url, { waitUntil: 'networkidle0' });
await page.waitForFunction(() => !document.querySelector('#loading') ||
  getComputedStyle(document.querySelector('#loading')).display === 'none', { timeout: 60000 });
// A visible cursor, since headless capture has none.
await page.evaluate(() => {
  const c = document.createElement('div');
  c.id = '__cur';
  c.innerHTML = '<svg width="22" height="22" viewBox="0 0 24 24"><path d="M4 2l16 11-7 1.2 4 7.3-2.8 1.5-4-7.4L4 21z" fill="#fff" stroke="#000" stroke-width="1.4" stroke-linejoin="round"/></svg>';
  Object.assign(c.style, { position: 'fixed', left: '-40px', top: '-40px', pointerEvents: 'none', zIndex: 99999,
    transform: 'translate(-3px,-1px)', transition: 'none' });
  document.body.appendChild(c);
  addEventListener('pointermove', e => { c.style.left = e.clientX + 'px'; c.style.top = e.clientY + 'px'; }, true);
  addEventListener('mousemove', e => { c.style.left = e.clientX + 'px'; c.style.top = e.clientY + 'px'; }, true);
});
await new Promise(r => setTimeout(r, 1500));

const frames = []; // [t, Buffer]
const cdp = await page.createCDPSession();
cdp.on('Page.screencastFrame', async f => {
  frames.push([f.metadata.timestamp, Buffer.from(f.data, 'base64')]);
  cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {});
});
await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 95, maxWidth: W * DSF, maxHeight: H * DSF, everyNthFrame: 1 });

// Helpers for scripts: smooth mouse moves on an eased path.
let pos = { x: W / 2, y: H / 2 };
const sleep = ms => new Promise(r => setTimeout(r, ms));
const ease = t => t < .5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2;
const move = async (x, y, ms = 600) => {
  const a = { ...pos }, n = Math.max(2, Math.round(ms / 16));
  for (let i = 1; i <= n; i++) { const k = ease(i / n); await page.mouse.move(a.x + (x - a.x) * k, a.y + (y - a.y) * k); await sleep(ms / n); }
  pos = { x, y };
};
const click = async (x, y, ms) => { await move(x, y, ms); await sleep(120); await page.mouse.down(); await sleep(70); await page.mouse.up(); await sleep(200); };
const drag = async (x1, y1, x2, y2, ms = 900) => { await move(x1, y1); await page.mouse.down(); await move(x2, y2, ms); await page.mouse.up(); };
const key = async k => { const parts = k.split('+'); for (const m of parts.slice(0, -1)) await page.keyboard.down(m);
  await page.keyboard.press(parts.at(-1)); for (const m of parts.slice(0, -1).reverse()) await page.keyboard.up(m); };
const type = (s, d = 70) => page.keyboard.type(s, { delay: d });
await page.mouse.move(pos.x, pos.y);

const t0 = Date.now() / 1000;
await run({ page, move, click, drag, key, type, sleep });
const t1 = Date.now() / 1000;
await cdp.send('Page.stopScreencast');
await browser.close();

// Resample to constant 30 fps and encode on the GPU.
frames.sort((a, b) => a[0] - b[0]);
const start = frames.find(f => f[0] >= t0 - 0.05)?.[0] ?? frames[0][0];
const n = Math.floor((t1 - start) * FPS);
const ff = spawn('ffmpeg', ['-v', 'error', '-y', '-f', 'image2pipe', '-framerate', `${FPS}`, '-c:v', 'mjpeg', '-i', '-',
  '-c:v', 'h264_nvenc', '-preset', 'p7', '-tune', 'hq', '-rc', 'vbr', '-cq', '16', '-b:v', '0', '-maxrate', '40M',
  '-pix_fmt', 'yuv420p', '-movflags', '+faststart', out], { stdio: ['pipe', 'inherit', 'inherit'] });
let j = 0;
for (let i = 0; i < n; i++) {
  const t = start + i / FPS;
  while (j + 1 < frames.length && frames[j + 1][0] <= t) j++;
  if (!ff.stdin.write(frames[j][1])) await new Promise(r => ff.stdin.once('drain', r));
}
ff.stdin.end();
await new Promise(r => ff.on('close', r));
console.log(`${out}: ${n} frames from ${frames.length} captured`);
