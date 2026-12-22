/**
 * Plays the real app the way a hand would, on a clock of its own: every picture is exactly 1/60 s after the last however long it takes to draw, so a
 * film of it shows what a fast machine shows. The same session gives the same log and the same film.
 *
 *   node tools/session.mjs sessions/NAME.mjs[,sessions/OTHER.mjs ...] OUT [key=value ...]      several go one after the other, each into OUT/NAME, with the room reset in between
 *     size=480x300  scale=1     fps=30  films twice as fast, for the eye only: the numbers are meant for 60    film=no  leaves the pictures out    sheet=6x4  a contact sheet as well    late=2  pictures until the graphics card answers    pack=yes  opens slower and takes a third of the memory, for two at once    profile=yes  where the page's time goes, in page.cpuprofile
 *
 * A session is { seconds, query?, play: [[t, what, ...], ...] }, or a function of the other keys that makes one. What:
 *   move x y | glide x y s        pointer, as a share of the picture's width and height
 *   onto { who, seg, off } s      pointer to a segment of a person, to { gun, part, off } or to { at }, wherever it is in the picture then; it follows for s seconds
 *   mouse b | free b              press and let go a button: 0 left, 1 middle, 2 right
 *   down KEY | up KEY | press KEY keyboard codes
 *   wheel dy [dx] [pinch]
 *   note TEXT                     a line in the log
 * With `fine: true` a session has every shape whole without a film too, for places as small as a wrist.
 * A session's `watch` names places like those of `onto`; the log then has where they are, in the world (`places`) and in the picture (`screen`).
 * Writes film.mp4 (silent), log.json (one entry a picture, what main.ts tells `window.seen`, and everyone's wounds) and prints what the session's own `check(log)` finds.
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
const { size = '480x300', scale = '1', fps = '60', film = 'yes', detail, sheet, late = '2', pack, profile, ...own } = Object.fromEntries(rest.map((a) => [a.slice(0, a.indexOf('=')), a.slice(a.indexOf('=') + 1)]));
const sessions = await Promise.all(file.split(',').map(async (f) => { const made = (await import(pathToFileURL(path.resolve(f)))).default; return { ...(typeof made === 'function' ? made(own) : made), out: file.includes(',') ? path.join(out, path.basename(f, '.mjs')) : out }; }));
const [w, h] = size.split('x').map(Number), draws = film !== 'no', rate = Number(fps);
// Coarse shapes are enough for numbers, but for a hand: at 40 its sleeve has holes.
const shapes = detail ?? (draws || sessions.some((s) => s.fine) ? 1 : 40);

const cacheDir = `/tmp/vite-session-${process.pid}`, port = 7200 + (process.pid % 700);
const server = await createServer({ root: web, logLevel: 'error', cacheDir, server: { host: '127.0.0.1', port, hmr: false, watch: null } });
await server.listen();
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 1 });
let code = 0, fail, cdp; const broke = new Promise((_, no) => { fail = no; }); broke.catch(() => {});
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
  window.seen = (what, canvas, frame) => {
    if (!c.on) return;
    c.seen = { ...structuredClone(what), wounds: frame.people.map((p) => p.wounds.length / 12) };
    c.poses = { people: frame.people.map((p) => p.bones.slice()), guns: frame.guns.map((g) => g.slice()), bodies: frame.bodies.slice(), props: frame.world.room.props };
    if (draws) c.picture = canvas.toDataURL('image/jpeg', 0.92);
  };
  /** Where a place is, in the world and in the picture as a share of its width and height. */
  window.where = ({ who, seg = 0, gun, part = 0, prop, at, off = [0, 0, 0] }) => {
    const { people, guns, bodies, props } = c.poses;
    const [b, k] = gun !== undefined ? [guns[gun], part * 7] : who !== undefined ? [people[who], seg * 7] : prop ? [bodies, props.findIndex((p) => p.id === prop) * 8 + 1] : [[...at, 0, 0, 0, 1], 0];
    const [x, y, z, qx, qy, qz, w] = b.slice(k, k + 7), [ox, oy, oz] = off, t = [2 * (qy * oz - qz * oy), 2 * (qz * ox - qx * oz), 2 * (qx * oy - qy * ox)];
    const p = [x + ox + w * t[0] + qy * t[2] - qz * t[1], y + oy + w * t[1] + qz * t[0] - qx * t[2], z + oz + w * t[2] + qx * t[1] - qy * t[0]];
    const { position: e, target, fovY } = c.seen.view, f = target.map((v, i) => v - e[i]), n = Math.hypot(...f), [fx, fy, fz] = f.map((v) => v / n), rn = Math.hypot(fx, fz), rx = -fz / rn, rz = fx / rn;
    const d = p.map((v, i) => v - e[i]), deep = d[0] * fx + d[1] * fy + d[2] * fz, h = Math.tan(fovY / 2) * deep;
    return { place: p, screen: [0.5 + (d[0] * rx + d[2] * rz) / h / (innerWidth / innerHeight) / 2, 0.5 - (-d[0] * rz * fy + d[1] * (rz * fx - rx * fz) + d[2] * rx * fy) / h / 2] };
  };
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
const go = (tx, ty) => { const x = Math.min(w - 1, Math.max(0, tx)), y = Math.min(h - 1, Math.max(0, ty)), m = { movementX: x - pointer.x, movementY: y - pointer.y }; Object.assign(pointer, { x, y }); return send('pointer', 'pointermove', at({ button: -1, ...m })); };
let glides = [], onto = null;
const does = {
  move: (x, y) => [go(x * w, y * h)],
  glide: (x, y, s, t) => { glides = [{ from: t, to: t + s, a: [pointer.x, pointer.y], b: [x * w, y * h] }]; return []; },
  onto: (place, s, t) => { onto = { place, from: t, to: t + Math.max(s, 1 / rate), a: [pointer.x, pointer.y] }; return []; },
  // While one button is down, browsers tell of others as movements.
  mouse: (b) => { const first = !pointer.buttons; pointer.buttons |= BIT[b]; return [send('pointer', first ? 'pointerdown' : 'pointermove', at({ button: b }))]; },
  free: (b) => { pointer.buttons &= ~BIT[b]; return [send('pointer', pointer.buttons ? 'pointermove' : 'pointerup', at({ button: b }))]; },
  down: (code) => [send('key', 'keydown', { code })],
  up: (code) => [send('key', 'keyup', { code })],
  press: (code) => [send('key', 'keydown', { code }), send('key', 'keyup', { code })],
  wheel: (dy, dx = 0, pinch = false) => [send('wheel', 'wheel', at({ deltaY: dy, deltaX: dx, ctrlKey: pinch }))],
  note: () => [],
};

/** One picture of the page's life: what the hand does, the clock a picture on, and everything the page then does until it waits for the next. */
const turn = (acts, watch = {}) => ask(async ([acts, watch, rate]) => {
  const c = window.clock, queue = c.queue;
  for (const a of acts) window.act(a.kind, a.type, a.init);
  Object.assign(c, { queue: [], seen: null, picture: null, t: c.t + 1000 / rate, frame: c.frame + 1 });
  for (const f of queue) f(c.t);
  const real = Date.now();
  // The worker's answer and late graphics answers arrive in real time.
  while (!c.queue.length && Date.now() - real < 120_000) await new Promise((go) => setTimeout(go, 1));
  await new Promise((go) => setTimeout(go, 6));
  const found = Object.entries(watch).map(([k, p]) => [k, window.where(p)]), pick = (f) => Object.fromEntries(found.map(([k, w]) => [k, w[f]]));
  return { seen: { ...c.seen, places: pick('place'), screen: pick('screen') }, picture: c.picture };
}, [acts, watch, rate]);

async function play({ out, ...session }, clock) {
  fs.mkdirSync(out, { recursive: true });
  const reel = draws ? spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-c:v', 'mjpeg', '-r', fps, '-i', '-', '-c:v', 'libx264', '-crf', '18', '-preset', 'veryfast', '-pix_fmt', 'yuv420p', path.join(out, 'film.mp4')], { stdio: ['pipe', 'inherit', 'inherit'] }) : null;
  Object.assign(pointer, { x: w / 2, y: h / 2, buttons: 0 }); glides = []; onto = null;
  const todo = [...session.play].sort((a, b) => a[0] - b[0]), log = [], frames = Math.round(session.seconds * rate), cells = sheet?.split('x').map(Number), keep = new Set();
  if (cells) { const n = cells[0] * cells[1]; for (let i = 0; i < n; i++) keep.add(Math.round((i * (frames - 1)) / Math.max(1, n - 1))); fs.rmSync(path.join(out, 'frames'), { recursive: true, force: true }); fs.mkdirSync(path.join(out, 'frames')); }
  for (let f = 0; f < frames; f++) {
    const t = f / rate, acts = [], notes = [];
    for (const g of glides) { const u = Math.min(1, (t - g.from) / (g.to - g.from)), s = u * u * (3 - 2 * u); acts.push(go(g.a[0] + (g.b[0] - g.a[0]) * s, g.a[1] + (g.b[1] - g.a[1]) * s)); }
    glides = glides.filter((g) => t < g.to);
    while (todo.length && todo[0][0] <= t + 1e-9) { const [, what, ...a] = todo.shift(); if (what === 'note') notes.push(a[0]); acts.push(...does[what](...a, ...(what === 'glide' || what === 'onto' ? [t] : []))); }
    if (onto) {
      const [x, y] = await ask((p) => window.where(p).screen, onto.place), u = Math.min(1, (t - onto.from + 1 / rate) / Math.min(0.25, onto.to - onto.from)), k = u * u * (3 - 2 * u);
      acts.unshift(go(onto.a[0] + (x * w - onto.a[0]) * k, onto.a[1] + (y * h - onto.a[1]) * k));
      if (t >= onto.to - 1e-9) onto = null;
    }
    const { seen, picture } = await turn(acts, session.watch);
    log.push({ t, ...(notes.length ? { notes } : {}), pointer: [pointer.x / w, pointer.y / h], ...seen });
    if (picture) {
      const jpg = Buffer.from(picture.slice(picture.indexOf(',') + 1), 'base64');
      if (!reel.stdin.write(jpg)) await new Promise((go) => reel.stdin.once('drain', go));
      if (keep.has(f)) fs.writeFileSync(path.join(out, 'frames', `${String(f).padStart(5, '0')}.jpg`), jpg);
    }
    if (profile && f === 20) { cdp = await page.context().newCDPSession(page); await cdp.send('Profiler.enable'); await cdp.send('Profiler.start'); }
    if (profile && f === 60) { fs.writeFileSync(path.join(out, 'page.cpuprofile'), JSON.stringify((await cdp.send('Profiler.stop')).profile)); }
    if (f % rate === rate - 1) console.log(`${clock()} s  ${t.toFixed(1)} s played`);
  }
  if (reel) { reel.stdin.end(); await new Promise((go) => reel.on('close', go)); }
  fs.writeFileSync(path.join(out, 'log.json'), JSON.stringify(log));
  if (cells && draws) execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-pattern_type', 'glob', '-i', path.join(out, 'frames', '*.jpg'), '-vf', `tile=${sheet}`, '-frames:v', '1', '-q:v', '3', path.join(out, 'sheet.jpg')]);
  if (session.check) for (const line of await session.check(log)) { console.log(line); if (line.startsWith('FAULT')) code = 1; }
  console.log(`${clock()} s  ${out}\n`);
}

try {
  const t0 = Date.now(), clock = () => ((Date.now() - t0) / 1000).toFixed(0).padStart(4);
  await page.goto(`${server.resolvedUrls.local[0]}?plain${pack ? '' : '&raw'}&scale=${scale}&detail=${shapes}`, { waitUntil: 'commit' });
  await Promise.race([broke, page.waitForSelector('#card button:enabled', { timeout: 400_000 })]);
  await ask(() => { document.querySelector('#card button').click(); window.clock.t = performance.now(); window.clock.on = true; });
  await Promise.race([broke, page.waitForFunction(() => window.clock.queue.length > 0, null, { polling: 20 })]);
  console.log(`${clock()} s  open`);
  for (const [i, session] of sessions.entries()) {
    // Between two sessions the room is opened again, which takes the worker real time.
    if (i) { await turn([send('key', 'keydown', { code: 'KeyN' }), send('key', 'keyup', { code: 'KeyN' })]); await turn([]); await turn([]); }
    while (!(await ask(() => Boolean(window.clock.poses)))) await turn([]);
    await play(session, clock);
  }
} catch (e) { console.error(`FAILED ${String(e).slice(0, 1500)}`); code = 1; }
await browser.close(); await server.close();
fs.rmSync(cacheDir, { recursive: true, force: true });
process.exit(code);
