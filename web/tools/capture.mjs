// Films scripted scenes without anyone at the keyboard. The same take gives the same pictures and the same sound.
//
// node tools/capture.mjs takes/shove.mjs out/dir [key=value ...]
//   size=1280x720   fps=60       pictures a second in the film; its speed follows from the take's own steps
//   only=film|frames|sheet|sound|data|moment    sheet=5x4 makes a contact sheet of evenly spaced pictures
//   stills=t,x,y,z,yaw,tilt,tall;...    single pictures from many sides in one go, put together in sheet.jpg, with events.json
//   from= to= every= samples=    in place of what the take says; other keys go to the take when it is a function
//
// `only=moment` keeps what the renderer was given, <ms>.bin, to look at with `node tools/shot.mjs` and `scene=moment&file=<path>`.
// Writes film.mp4 with sound, sound.wav, score.json (all events, for sound/render_wav), frames/ when asked, notes.json.
import { createServer } from 'vite';
import { createRequire } from 'node:module';
import { execFileSync, execSync, spawn } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';
import fs from 'node:fs';

const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'), repo = path.dirname(web);
const require = createRequire(import.meta.url);
const { chromium } = (() => { try { return require('playwright'); } catch { return require(path.join(execSync('npm root -g').toString().trim(), 'playwright')); } })();

const [file, out, ...rest] = process.argv.slice(2);
if (!file || !out) { console.error('usage: node tools/capture.mjs take.mjs out/dir [key=value ...]'); process.exit(2); }
const args = Object.fromEntries(rest.map((a) => [a.slice(0, a.indexOf('=')), a.slice(a.indexOf('=') + 1)]));
const { size = '1280x720', fps = '60', stills: poses, only = poses ? 'frames' : 'film', sheet, ...own } = args;
const made = (await import(pathToFileURL(path.resolve(file)))).default;
const take = typeof made === 'function' ? made(own) : made;
for (const k of ['from', 'to', 'every', 'samples']) if (own[k]) take[k] = Number(own[k]);
if (poses) {
  take.stills = poses.split(';').map((p) => p.split(',').map(Number)).map(([t, x, y, z, yaw, tilt, tall]) => ({ t, at: [x, y, z], yaw, tilt, tall })).sort((a, b) => a.t - b.t);
  take.samples ??= 4;
}
const [w, h] = size.split('x').map(Number);
fs.mkdirSync(out, { recursive: true });

const cacheDir = `/tmp/vite-capture-${process.pid}`;
const server = await createServer({ root: web, logLevel: 'error', cacheDir, server: { host: '127.0.0.1', port: 7200 + (process.pid % 700), hmr: false, watch: null } });
await server.listen();
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 1 });
const seen = new Set();
let fail; const broke = new Promise((_, no) => { fail = no; }); broke.catch(() => {});
page.on('console', (m) => { const t = m.text().slice(0, 1200); if (m.type() !== 'debug' && !t.includes('GPU stall') && !seen.has(t) && seen.size < 30) { seen.add(t); console.log(`[${m.type()}] ${t}`); } });
page.on('pageerror', (e) => fail(new Error(`page: ${e.message}\n${e.stack?.slice(0, 1200)}`)));
const ask = (f, a) => Promise.race([broke, page.evaluate(f, a)]);

let code = 0;
try {
  const t0 = Date.now(), clock = () => ((Date.now() - t0) / 1000).toFixed(1).padStart(6);
  await page.goto(`${server.resolvedUrls.local[0]}?studio`, { waitUntil: 'commit' });
  await Promise.race([broke, page.waitForFunction(() => window.studio, null, { timeout: 120_000 })]);
  const { times } = await ask(([t, a, b]) => window.studio.open(t, a, b), [take, w, h]);
  console.log(`${clock()} s  open, ${times.length} pictures`);
  const draws = !['sound', 'data', 'moment'].includes(only), stills = only === 'frames' || only === 'sheet' || sheet;
  const [cols, rows] = (sheet ?? '5x4').split('x').map(Number), wanted = new Set(only === 'frames' ? times.keys() : Array.from({ length: cols * rows }, (_, i) => Math.round((i * (times.length - 1)) / Math.max(1, cols * rows - 1))));
  if (stills) { fs.rmSync(path.join(out, 'frames'), { recursive: true, force: true }); fs.mkdirSync(path.join(out, 'frames'), { recursive: true }); }
  const film = draws && only === 'film' ? spawn('ffmpeg', ['-y', '-loglevel', 'error', '-f', 'image2pipe', '-c:v', 'mjpeg', '-r', fps, '-i', '-', '-c:v', 'libx264', '-crf', '17', '-preset', 'veryfast', '-pix_fmt', 'yuv420p', path.join(out, 'silent.mp4')], { stdio: ['pipe', 'inherit', 'inherit'] }) : null;
  const notes = [];
  for (const [i, t] of times.entries()) {
    const draw = draws && (only !== 'sheet' || wanted.has(i)) ? 'jpeg' : null;
    const r = await ask((x) => window.studio.next(x), draw);
    notes.push({ t, ...r.notes });
    if (only === 'moment') fs.writeFileSync(path.join(out, `${(t * 1000).toFixed(0)}.bin`), Buffer.from(await ask(keep), 'base64'));
    if (draw) {
      const jpg = Buffer.from(r.picture.slice(r.picture.indexOf(',') + 1), 'base64');
      if (film && !film.stdin.write(jpg)) await new Promise((go) => film.stdin.once('drain', go));
      if (stills && wanted.has(i)) fs.writeFileSync(path.join(out, 'frames', `${String(i).padStart(5, '0')}_${(t * 1000).toFixed(2)}ms.jpg`), jpg);
    }
    if (i % 60 === 59) console.log(`${clock()} s  picture ${i + 1}, ${t.toFixed(3)} s in`);
  }
  if (film) { film.stdin.end(); await new Promise((go) => film.on('close', go)); }
  fs.writeFileSync(path.join(out, 'notes.json'), JSON.stringify(notes));
  if (poses && draws) montage(Math.min(2, take.stills.length)); else if (stills && only !== 'frames') montage(cols);
  const score = await ask(() => window.studio.score());
  if (poses) fs.writeFileSync(path.join(out, 'events.json'), JSON.stringify(score.events)); else sound(score, times);
  if (film) {
    execFileSync('ffmpeg', ['-y', '-loglevel', 'error', '-i', path.join(out, 'silent.mp4'), '-i', path.join(out, 'sound.wav'), '-c:v', 'copy', '-c:a', 'aac', '-b:a', '256k', '-shortest', '-movflags', '+faststart', path.join(out, 'film.mp4')]);
    fs.rmSync(path.join(out, 'silent.mp4'));
  }
  const sim = notes.slice(1).reduce((a, n) => a + n.sim, 0), span = times.at(-1) - times[0], worst = Math.max(...notes.slice(1).map((n, i) => n.sim / 1000 / (times[i + 1] - times[i])));
  console.log(`simulation ran at ${(sim / 1000 / span).toFixed(2)} s a second, ${worst.toFixed(2)} at worst`);
  console.log(`${clock()} s  ${fs.readdirSync(out).map((f) => path.join(out, f)).join('  ')}`);
} catch (e) { console.error(`FAILED ${String(e).slice(0, 2500)}`); code = 1; }
await browser.close();
await server.close();
fs.rmSync(cacheDir, { recursive: true, force: true });
process.exit(code);

/** Runs in the page: the frame as JSON with its arrays behind it, each `{$: type, at, n}`. */
function keep() {
  const parts = [], seen = new Map(); let at = 0;
  const put = (a) => { if (!seen.has(a)) { seen.set(a, { $: a.constructor.name, at, n: a.length }); const size = Math.ceil(a.byteLength / 8) * 8, b = new Uint8Array(size); b.set(new Uint8Array(a.buffer, a.byteOffset, a.byteLength)); parts.push(b); at += size; } return seen.get(a); };
  const head = new TextEncoder().encode(JSON.stringify(window.studio.moment(), (_, v) => (ArrayBuffer.isView(v) ? put(v) : v)));
  return new Promise((go) => { const f = new FileReader(); f.onload = () => go(f.result.slice(f.result.indexOf(',') + 1)); f.readAsDataURL(new Blob([new Uint32Array([head.length, 0]), ...parts, head])); });
}

/** Sound runs at the film's speed, so a slowed picture has slowed sound. */
function sound(score, times) {
  const rate = Number(fps), scale = [];
  for (let i = 0; i + 1 < times.length; i++) { const s = (times[i + 1] - times[i]) * rate; if (!scale.length || Math.abs(scale.at(-1)[1] - s) > 1e-6) scale.push([i / rate, s]); }
  const from = times[0];
  const events = score.events.filter((e) => e[1] >= from).map((e) => [e[0], e[1] - from, ...e.slice(2)]);
  const { ears, ...rest } = score, listener = ears.map((e, i) => [i / rate, ...e]);
  const doc = { ...rest, listener, events, seed: Number(own.seed ?? 1), duration: times.length / rate, scale: scale.length ? scale : 1 };
  fs.writeFileSync(path.join(out, 'score.json'), JSON.stringify(doc));
  execFileSync('cargo', ['run', '-q', '--release', '--bin', 'render_wav', '--', path.resolve(out, 'score.json'), path.resolve(out, 'sound.wav')], { cwd: path.join(repo, 'sound'), stdio: 'inherit' });
}

function montage(cols) {
  const dir = path.join(out, 'frames'), list = fs.readdirSync(dir).sort();
  const input = list.flatMap((f) => ['-i', path.join(dir, f)]), cell = Math.min(w, Math.round(2400 / cols / 2) * 2), ch = Math.round((cell * h) / w / 2) * 2;
  const scale = list.map((_, i) => `[${i}]scale=${cell}:${ch}:flags=area[s${i}]`).join(';'), layout = list.map((_, i) => `${(i % cols) * cell}_${Math.floor(i / cols) * ch}`).join('|');
  execFileSync('ffmpeg', ['-y', '-loglevel', 'error', ...input, '-filter_complex', list.length > 1 ? `${scale};${list.map((_, i) => `[s${i}]`).join('')}xstack=inputs=${list.length}:layout=${layout}` : `[0]scale=${cell}:${ch}`, '-frames:v', '1', '-q:v', '3', path.join(out, 'sheet.jpg')]);
}
