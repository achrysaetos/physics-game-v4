// Shows that a change left the shop alone: node tools/same.mjs note|check [file=/tmp/same.json] [only=wide,marks]
//
// `note` draws the stills below and writes down the md5 of each, its draws and triangles, and what the graphics card was given
// as shaders (as the browser translated them, so switched-off parts and comments do not count). `check` does the same and says
// what differs. The pictures with it go to <file>.d/.
import { createServer } from 'vite';
import { createRequire } from 'node:module';
import { createHash } from 'node:crypto';
import { execSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import fs from 'node:fs';

const [mode = 'check', ...rest] = process.argv.slice(2), args = Object.fromEntries(rest.map((a) => a.split('=')));
const file = args.file ?? '/tmp/same.json', dir = `${file}.d`, SAMPLES = 2;
const STILLS = {
  wide: 'view=wide', front: 'view=west', windows: 'view=r_windows&scene=empty', corner: 'view=r_sw&debug=linear', man: 'view=man&scene=marks',
  flash: 'view=flash&t=2&dt=0.0166&scene=dust', scars: 'view=entry,exit&scene=scars,marks,shards', panes: 'view=glass&scene=craze', ruin: 'view=ruin&scene=ruin',
  played: 'view=west&warm=3&samples=0&t=2.01&scene=run,dust,bullet', coarse: 'view=wide&warm=2&samples=0&tier=6',
  light: 'view=wide&debug=irradiance', sky: 'view=~-5_1.4_1_1.9_0.1_3',
  // A moment of the real game has a world of its own, so it gets a page of its own.
  chips: 'scene=moment&file=/mnt/project-files/air/moments/floor-hit-50ms.bin&view=~1_0.1_0.5_0.4_0.5_2',
};
const only = args.only?.split(',') ?? Object.keys(STILLS);
const require = createRequire(import.meta.url);
const { chromium } = (() => { try { return require('playwright'); } catch { return require(path.join(execSync('npm root -g').toString().trim(), 'playwright')); } })();
const md5 = (b) => createHash('md5').update(b).digest('hex');

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'), cacheDir = `/tmp/vite-same-${process.pid}`;
const server = await createServer({ root, logLevel: 'silent', cacheDir, server: { host: '127.0.0.1', port: 6100 + (process.pid % 500), hmr: false, watch: null, fs: { allow: ['..', '/tmp/render', '/mnt/project-files'] } } });
await server.listen();
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width: 480, height: 300 }, deviceScaleFactor: 1 });
page.on('pageerror', (e) => { console.error(e.message); process.exit(1); });
page.on('console', (m) => { if (m.type() === 'error') console.error(m.text().slice(0, 1500)); });
await page.addInitScript(() => {
  let s = 1; Math.random = () => { s = Math.imul(s ^ (s >>> 15), 0x2c1b3c6d) + 0x9e3779b9 | 0; return ((s ^ (s >>> 13)) >>> 0) / 2 ** 32; };
  const P = WebGL2RenderingContext.prototype, compile = P.compileShader; window.shaders = new Set();
  P.compileShader = function (x) { compile.call(this, x); const d = this.getExtension('WEBGL_debug_shaders'); window.shaders.add(d.getTranslatedShaderSource(x)); };
  window.work = { draws: 0, shapes: 0, sent: 0 };
  for (const [k, n] of [['drawElements', 1], ['drawElementsInstanced', 1], ['drawArrays', 2], ['drawArraysInstanced', 2]]) { const f = P[k]; P[k] = function (...a) { window.work.draws++; window.work.shapes += a[n] * (a.length > n + 1 && k.endsWith('Instanced') ? a.at(-1) : 1); return f.apply(this, a); }; }
});
const open = async () => { await page.goto(`${server.resolvedUrls.local[0]}render.html`, { waitUntil: 'commit' }); await page.waitForFunction(() => window.shoot, null, { timeout: 60_000 }); };
await open();
const now = {}, shaders = new Set();
const gather = async () => { for (const s of await page.evaluate(() => [...window.shaders])) shaders.add(s); };
fs.mkdirSync(dir, { recursive: true });
for (const name of only) {
  const q = STILLS[name], from = Date.now();
  if (q.includes('file=')) { await gather(); await open(); }
  const { list, work } = await page.evaluate(async (q) => { const at = { ...window.work }; const list = await window.shoot(q); return { list, work: [window.work.draws - at.draws, window.work.shapes - at.shapes] }; }, q.includes('samples=') ? q : `${q}&samples=${SAMPLES}`);
  for (const s of list) {
    const png = Buffer.from(s.png.split(',')[1], 'base64'), key = list.length > 1 ? `${name}-${s.name}` : name;
    now[key] = md5(png); fs.writeFileSync(path.join(dir, `${key}${mode === 'note' ? '' : '-now'}.png`), png);
  }
  now[`${name} draws`] = work.join(' ');
  console.error(`${name} ${((Date.now() - from) / 1000).toFixed(1)} s`);
}
await gather();
if (only.length === Object.keys(STILLS).length) { now.shaders = md5([...shaders].map(md5).sort().join()); fs.writeFileSync(path.join(dir, `shaders${mode === 'note' ? '' : '-now'}.txt`), [...shaders].sort().join('\n=====\n')); }
await browser.close(); await server.close(); fs.rmSync(cacheDir, { recursive: true, force: true });
if (mode === 'note') { fs.writeFileSync(file, JSON.stringify(now, null, 1)); console.log(`${Object.keys(now).length} noted in ${file}, ${shaders.size} shaders`); }
else {
  const was = JSON.parse(fs.readFileSync(file, 'utf8')), off = Object.keys(now).filter((k) => now[k] !== was[k]);
  console.log(off.length ? `DIFFERENT: ${off.map((k) => (k === 'shaders' ? k : `${k} (${was[k]} -> ${now[k]})`)).join(', ')}` : `the same: ${Object.keys(now).length} sums`);
  process.exitCode = off.length ? 1 : 0;
}
