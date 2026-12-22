/**
 * Plays the real app by hand, slowly: node tools/review/hand.mjs OUT [WxH] < commands   (or from a fifo: mkfifo h; tail -f h | node ... &)
 * Every picture drawn moves the world by at most 1/30 s, however long it takes to draw, so the pictures kept make a film at real speed.
 *   move X Y       the pointer, 0 to 1 across and down      down / up        the left button        turn DX DY  right drag, pixels
 *   glide X Y N    the pointer moves there over N pictures, as a hand would
 *   wheel N        zoom, minus is nearer                    key K [N]        holds a key for N pictures (default a tap)
 *   wait N         N pictures                               shot NAME        keeps the picture on the screen
 *   rec NAME       starts a film of every picture           cut              ends it and writes NAME.mp4 at 30 pictures a second
 *   quit
 */
import { createRequire } from 'node:module';
import { execSync, spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import fs from 'node:fs';

const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../web');
const { createServer } = await import(path.join(web, 'node_modules/vite/dist/node/index.js'));
const { chromium } = createRequire(import.meta.url)(path.join(execSync('npm root -g').toString().trim(), 'playwright'));
const [out = '/tmp/hand', size = '1280x720'] = process.argv.slice(2), [w, h] = size.split('x').map(Number), port = 7200 + (process.pid % 700);
fs.mkdirSync(out, { recursive: true });
const server = await createServer({ root: web, logLevel: 'error', cacheDir: `/tmp/vite-hand-${process.pid}`, server: { host: '127.0.0.1', port, hmr: false, watch: null } });
await server.listen();
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width: w, height: h } });
page.on('console', (m) => { if (m.type() === 'error') console.log('page:', m.text().slice(0, 400)); });
page.on('pageerror', (e) => console.log('page error:', e.message.slice(0, 400)));

let film = null;
await page.exposeFunction('__keep', (b64) => { if (film) film.stdin.write(Buffer.from(b64, 'base64')); });
await page.addInitScript(() => {
  const get = HTMLCanvasElement.prototype.getContext;
  HTMLCanvasElement.prototype.getContext = function (kind, o) { return get.call(this, kind, { ...o, preserveDrawingBuffer: true }); };
  window.__n = 0; window.__rec = false;
  const raf = window.requestAnimationFrame.bind(window);
  // What the last picture left on the canvas is kept before the next one is drawn over it.
  window.requestAnimationFrame = (f) => raf((t) => {
    window.__n++;
    if (window.__rec) { const c = document.querySelector('#view'); window.__keep(c.toDataURL('image/jpeg', 0.93).split(',')[1]); }
    f(t);
  });
});
const t0 = Date.now(), say = (s) => console.log(`${((Date.now() - t0) / 1000).toFixed(0).padStart(5)} s  ${s}`);
await page.goto(`http://127.0.0.1:${port}/?longest=${1 / 30}&scale=1`);
await page.click('#card button', { timeout: 600000 });
say('in the room');
const { mouse, keyboard } = page;
const wait = async (n) => { const to = (await page.evaluate(() => window.__n)) + n; await page.waitForFunction((k) => window.__n >= k, to, { timeout: 3600000, polling: 50 }); };
const at = { x: 0.5, y: 0.5 };
const cut = async () => { if (!film) return; await page.evaluate(() => { window.__rec = false; }); await page.waitForTimeout(500); const f = film; film = null; const over = new Promise((r) => f.on('close', r)); f.stdin.end(); await over; };
const DO = {
  move: async (x, y) => { at.x = +x; at.y = +y; await mouse.move(x * w, y * h); },
  glide: async (x, y, n) => { const [a, b] = [at.x, at.y]; for (let i = 1; i <= +n; i++) { const k = i / +n, e = k * k * (3 - 2 * k); await DO.move(a + (+x - a) * e, b + (+y - b) * e); await wait(1); } },
  down: () => mouse.down(), up: () => mouse.up(),
  turn: async (dx, dy) => { await mouse.down({ button: 'right' }); await mouse.move(at.x * w + +dx, at.y * h + +dy, { steps: 6 }); await mouse.up({ button: 'right' }); await mouse.move(at.x * w, at.y * h); },
  wheel: (n) => mouse.wheel(0, 100 * n),
  key: async (k, n) => { if (!n) return keyboard.press(k); await keyboard.down(k); await wait(+n); await keyboard.up(k); },
  hold: (k) => keyboard.down(k), let: (k) => keyboard.up(k),
  wait: (n) => wait(+n),
  shot: async (name) => { const b = await page.evaluate(() => document.querySelector('#view').toDataURL('image/jpeg', 0.93)); fs.writeFileSync(path.join(out, `${name}.jpg`), Buffer.from(b.split(',')[1], 'base64')); },
  rec: async (name) => { await cut(); film = spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-c:v', 'mjpeg', '-r', '30', '-i', '-', '-c:v', 'libx264', '-crf', '17', '-preset', 'veryfast', '-pix_fmt', 'yuv420p', path.join(out, `${name}.mp4`)], { stdio: ['pipe', 'inherit', 'inherit'] }); await page.evaluate(() => { window.__rec = true; }); },
  cut,
};
for await (const line of createInterface({ input: process.stdin })) {
  const [name, ...args] = line.trim().split(/\s+/);
  if (!name || name.startsWith('#')) continue;
  if (name === 'quit') break;
  if (!DO[name]) { say(`? ${line}`); continue; }
  try { await DO[name](...args); say(line.trim()); } catch (e) { say(`${line.trim()}  FAILED ${e.message.slice(0, 200)}`); }
}
await cut(); await browser.close(); await server.close();
process.exit(0);
