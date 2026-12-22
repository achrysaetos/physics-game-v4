/**
 * Plays the real app the way a hand would, on a clock of its own: every picture is exactly 1/60 s after the last however long it takes to draw, so a
 * film of it shows what a fast machine shows. The same session gives the same log and the same film.
 *
 *   node tools/session.mjs sessions/NAME.mjs OUT [key=value ...]
 *     size=480x300  scale=1     film=no  leaves the pictures out    sheet=6x4  a contact sheet as well    late=2  pictures until the graphics card answers
 *
 * A session is { seconds, query?, play: [[t, what, ...], ...] }, or a function of the other keys that makes one. What:
 *   move x y | glide x y s        pointer, as a share of the picture's width and height
 *   mouse b | free b              press and let go a button: 0 left, 1 middle, 2 right
 *   down KEY | up KEY | press KEY keyboard codes
 *   wheel dy [dx] [pinch]
 *   note TEXT                     a line in the log
 * Writes film.mp4 (silent), log.json (one entry a picture, what main.ts tells `window.seen`) and prints what the session's own `check(log)` finds.
 */
import { createServer } from 'vite';
import { createRequire } from 'node:module';
import { execFileSync, execSync, spawn } from 'node:child_process';
import { pathToFileURL } from 'node:url';
import path from 'node:path';
import fs from 'node:fs';

const web = path.resolve(import.meta.dirname, '..');
const { chromium } = createRequire(import.meta.url)(path.join(execSync('npm root -g').toString().trim(), 'playwright'));
const [file, out, ...rest] = process.argv.slice(2);
if (!file || !out) { console.error('usage: node tools/session.mjs session.mjs out/dir [key=value ...]'); process.exit(2); }
const { size = '480x300', scale = '1', film = 'yes', sheet, late = '2', ...own } = Object.fromEntries(rest.map((a) => [a.slice(0, a.indexOf('=')), a.slice(a.indexOf('=') + 1)]));
const made = (await import(pathToFileURL(path.resolve(file)))).default, session = typeof made === 'function' ? made(own) : made;
const [w, h] = size.split('x').map(Number), draws = film !== 'no';
fs.mkdirSync(out, { recursive: true });

const cacheDir = `/tmp/vite-session-${process.pid}`, port = 7200 + (process.pid % 700);
const server = await createServer({ root: web, logLevel: 'error', cacheDir, server: { host: '127.0.0.1', port, hmr: false, watch: null } });
await server.listen();
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 1 });
let code = 0, fail; const broke = new Promise((_, no) => { fail = no; }); broke.catch(() => {});
page.on('console', (m) => { if (m.type() === 'error') { code = 1; console.log(`[error] ${m.text().slice(0, 800)}`); } });
page.on('pageerror', (e) => fail(new Error(`page: ${e.message}\n${e.stack?.slice(0, 800)}`)));
const ask = (f, a) => Promise.race([broke, page.evaluate(f, a)]);

/** Runs in the page before anything else: a clock that only moves when told, and a graphics card that answers late. */
await page.addInitScript(({ late, draws }) => {
  const now = performance.now.bind(performance), raf = requestAnimationFrame.bind(window);
  const c = (window.clock = { on: false, t: 0, frame: 0, queue: [], seen: null, picture: null });
  performance.now = () => (c.on ? c.t : now());
  window.requestAnimationFrame = (f) => (c.on ? c.queue.push(f) : raf(f));
  const GL = WebGL2RenderingContext.prototype, fence = GL.fenceSync, wait = GL.clientWaitSync, born = new WeakMap();
  GL.fenceSync = function (...a) { const s = fence.apply(this, a); if (s) born.set(s, c.frame); return s; };
  GL.clientWaitSync = function (s, ...a) { return c.on && c.frame < (born.get(s) ?? 0) + late ? this.TIMEOUT_EXPIRED : wait.call(this, s, ...a); };
  const capture = Element.prototype.setPointerCapture;
  Element.prototype.setPointerCapture = function (id) { try { capture.call(this, id); } catch { /* A made-up pointer cannot be captured. */ } };
  window.seen = (what, canvas) => { if (!c.on) return; c.seen = structuredClone(what); if (draws) c.picture = canvas.toDataURL('image/jpeg', 0.92); };
  window.act = (kind, type, init) => {
    const canvas = document.querySelector('#view');
    if (kind === 'key') dispatchEvent(new KeyboardEvent(type, { bubbles: true, cancelable: true, ...init }));
    else if (kind === 'wheel') canvas.dispatchEvent(new WheelEvent('wheel', { bubbles: true, cancelable: true, ...init }));
    else canvas.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, pointerId: 1, pointerType: 'mouse', isPrimary: true, ...init }));
  };
}, { late: Number(late), draws });

const pointer = { x: w / 2, y: h / 2, buttons: 0 };
const BIT = [1, 4, 2];
const send = (kind, type, init) => ({ kind, type, init });
const at = (extra) => ({ clientX: pointer.x, clientY: pointer.y, buttons: pointer.buttons, ...extra });
const go = (x, y) => { const m = { movementX: x - pointer.x, movementY: y - pointer.y }; Object.assign(pointer, { x, y }); return send('pointer', 'pointermove', at({ button: -1, ...m })); };
let glides = [];
const does = {
  move: (x, y) => [go(x * w, y * h)],
  glide: (x, y, s, t) => { glides = [{ from: t, to: t + s, a: [pointer.x, pointer.y], b: [x * w, y * h] }]; return []; },
  mouse: (b) => { pointer.buttons |= BIT[b]; return [send('pointer', 'pointerdown', at({ button: b }))]; },
  free: (b) => { pointer.buttons &= ~BIT[b]; return [send('pointer', 'pointerup', at({ button: b }))]; },
  down: (code) => [send('key', 'keydown', { code })],
  up: (code) => [send('key', 'keyup', { code })],
  press: (code) => [send('key', 'keydown', { code }), send('key', 'keyup', { code })],
  wheel: (dy, dx = 0, pinch = false) => [send('wheel', 'wheel', at({ deltaY: dy, deltaX: dx, ctrlKey: pinch }))],
  note: () => [],
};

try {
  const t0 = Date.now(), clock = () => ((Date.now() - t0) / 1000).toFixed(0).padStart(4);
  await page.goto(`${server.resolvedUrls.local[0]}?scale=${scale}${session.query ? `&${session.query}` : ''}`, { waitUntil: 'commit' });
  await Promise.race([broke, page.waitForSelector('#card button:enabled', { timeout: 400_000 })]);
  await ask(() => { document.querySelector('#card button').click(); window.clock.t = performance.now(); window.clock.on = true; });
  await Promise.race([broke, page.waitForFunction(() => window.clock.queue.length > 0, null, { polling: 20 })]);
  console.log(`${clock()} s  open`);
  const reel = draws ? spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-c:v', 'mjpeg', '-r', '60', '-i', '-', '-c:v', 'libx264', '-crf', '18', '-preset', 'veryfast', '-pix_fmt', 'yuv420p', path.join(out, 'film.mp4')], { stdio: ['pipe', 'inherit', 'inherit'] }) : null;
  const todo = [...session.play].sort((a, b) => a[0] - b[0]), log = [], frames = Math.round(session.seconds * 60), cells = sheet?.split('x').map(Number), keep = new Set();
  if (cells) { const n = cells[0] * cells[1]; for (let i = 0; i < n; i++) keep.add(Math.round((i * (frames - 1)) / Math.max(1, n - 1))); fs.rmSync(path.join(out, 'frames'), { recursive: true, force: true }); fs.mkdirSync(path.join(out, 'frames')); }
  for (let f = 0; f < frames; f++) {
    const t = f / 60, acts = [], notes = [];
    for (const g of glides) { const u = Math.min(1, (t - g.from) / (g.to - g.from)), s = u * u * (3 - 2 * u); acts.push(go(g.a[0] + (g.b[0] - g.a[0]) * s, g.a[1] + (g.b[1] - g.a[1]) * s)); }
    glides = glides.filter((g) => t < g.to);
    while (todo.length && todo[0][0] <= t + 1e-9) { const [, what, ...a] = todo.shift(); if (what === 'note') notes.push(a[0]); acts.push(...does[what](...a, ...(what === 'glide' ? [t] : []))); }
    const { seen, picture } = await ask(async (acts) => {
      const c = window.clock, queue = c.queue;
      for (const a of acts) window.act(a.kind, a.type, a.init);
      Object.assign(c, { queue: [], seen: null, picture: null, t: c.t + 1000 / 60, frame: c.frame + 1 });
      for (const f of queue) f(c.t);
      const real = Date.now();
      // The worker's answer and late graphics answers arrive in real time.
      while (!c.queue.length && Date.now() - real < 120_000) await new Promise((go) => setTimeout(go, 1));
      await new Promise((go) => setTimeout(go, 6));
      return { seen: c.seen, picture: c.picture };
    }, acts);
    log.push({ t, ...(notes.length ? { notes } : {}), pointer: [pointer.x / w, pointer.y / h], ...seen });
    if (picture) {
      const jpg = Buffer.from(picture.slice(picture.indexOf(',') + 1), 'base64');
      if (!reel.stdin.write(jpg)) await new Promise((go) => reel.stdin.once('drain', go));
      if (keep.has(f)) fs.writeFileSync(path.join(out, 'frames', `${String(f).padStart(5, '0')}.jpg`), jpg);
    }
    if (f % 60 === 59) console.log(`${clock()} s  ${t.toFixed(1)} s played`);
  }
  if (reel) { reel.stdin.end(); await new Promise((go) => reel.on('close', go)); }
  fs.writeFileSync(path.join(out, 'log.json'), JSON.stringify(log));
  if (cells && draws) execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-pattern_type', 'glob', '-i', path.join(out, 'frames', '*.jpg'), '-vf', `tile=${sheet}`, '-frames:v', '1', '-q:v', '3', path.join(out, 'sheet.jpg')]);
  if (session.check) for (const line of await session.check(log)) { console.log(line); if (line.startsWith('FAULT')) code = 1; }
  console.log(`${clock()} s  ${out}`);
} catch (e) { console.error(`FAILED ${String(e).slice(0, 1500)}`); code = 1; }
await browser.close(); await server.close();
fs.rmSync(cacheDir, { recursive: true, force: true });
process.exit(code);
