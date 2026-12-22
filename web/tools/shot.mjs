// node tools/shot.mjs out.png "scene=room&frames=24" [width height]
// Serves web/ through a private Vite, renders one still in Chromium, saves the PNG.
import { createServer } from 'vite';
import { createRequire } from 'node:module';
import { execSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import path from 'node:path';
import fs from 'node:fs';

const require = createRequire(import.meta.url);
const loadPlaywright = () => {
  try { return require('playwright'); } catch {}
  return require(path.join(execSync('npm root -g').toString().trim(), 'playwright'));
};
const { chromium } = loadPlaywright();

const [out = '/tmp/render/shot.png', query = '', w = '1440', h = '900'] = process.argv.slice(2);
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const server = await createServer({
  root, logLevel: 'silent', cacheDir: `/tmp/vite-shot-${process.pid}`,
  server: { host: '127.0.0.1', port: 5200 + (process.pid % 500), hmr: false, watch: null },
});
await server.listen();
const browser = await chromium.launch({
  args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'],
});
let failed = false;
try {
  const page = await browser.newPage({ viewport: { width: +w, height: +h }, deviceScaleFactor: 1 });
  const seen = new Set();
  page.on('console', (m) => {
    let t = m.text();
    if (m.type() === 'debug') return;
    if (t.includes('Shader Error')) t = `shader ${t.match(/Material Name: (.*)/)?.[1]}\n${t.split('\n').filter((l) => /ERROR|^>/.test(l)).slice(0, 12).join('\n')}`;
    if (seen.has(t)) return;
    seen.add(t);
    if (seen.size < 40) console.log(`[${m.type()}] ${t.slice(0, 1500)}`);
  });
  page.on('pageerror', (e) => { failed = true; console.log('[pageerror]', e.message, e.stack?.slice(0, 1200)); });
  const t0 = Date.now();
  await page.goto(`${server.resolvedUrls.local[0]}render.html?${query}`, { waitUntil: 'commit' });
  const shots = await page.waitForFunction(() => window.__shots, null, { timeout: 900_000, polling: 200 });
  fs.mkdirSync(path.dirname(out), { recursive: true });
  const list = await shots.jsonValue();
  list.forEach((s, i) => {
    const file = list.length === 1 ? out : out.replace(/\.png$/, `-${s.name ?? i}.png`);
    fs.writeFileSync(file, Buffer.from(s.png.split(',')[1], 'base64'));
    console.log(file);
  });
  console.log(`${((Date.now() - t0) / 1000).toFixed(1)} s`);
} catch (e) { failed = true; console.log(String(e).slice(0, 2000)); }
finally { await browser.close(); await server.close(); fs.rmSync(`/tmp/vite-shot-${process.pid}`, { recursive: true, force: true }); }
process.exit(failed ? 1 : 0);
