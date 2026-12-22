// node web/src/audio/dev/listen.mjs out.wav
// Plays the test page in headless Chromium: asleep until a click, then a shot, slow motion, a rewind.
import { execSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const require = createRequire(path.join(root, 'package.json'));
const { createServer } = await import(require.resolve('vite').replace(/index\.cjs$/, 'dist/node/index.js'));
const load = (name) => {
  try { return require(name); } catch {}
  return require(path.join(execSync('npm root -g').toString().trim(), name));
};
const { chromium } = load('playwright');
const out = process.argv[2] ?? '/tmp/sound/browser.wav';
const cache = `/tmp/vite-listen-${process.pid}`;

const server = await createServer({
  root, logLevel: 'error', cacheDir: cache,
  server: { host: '127.0.0.1', port: 5700 + (process.pid % 200), hmr: false, watch: null },
});
await server.listen();
const browser = await chromium.launch();
let failed = false;
try {
  const page = await browser.newPage();
  for (const [event, text] of [['console', (m) => m.type() === 'error' && m.text()], ['pageerror', (e) => e.stack]]) {
    page.on(event, (x) => { const t = text(x); if (t && !t.includes('favicon')) { failed = true; console.log(t); } });
  }
  await page.goto(`${server.resolvedUrls.local[0]}src/audio/dev/index.html`);
  await page.waitForFunction(() => window.__ready, null, { timeout: 60_000 });
  await page.mouse.click(200, 200);
  await page.waitForTimeout(300);
  const r = await page.evaluate(() => window.__listen());
  console.log(`before the click: ${r.before}, after: ${r.after}, ${r.left.length / r.rate} s at ${r.rate} Hz`, r.stats);
  const data = Buffer.alloc(r.left.length * 8);
  r.left.forEach((x, i) => { data.writeFloatLE(x, i * 8); data.writeFloatLE(r.right[i], i * 8 + 4); });
  const head = Buffer.alloc(44);
  head.write('RIFF', 0); head.writeUInt32LE(36 + data.length, 4); head.write('WAVEfmt ', 8); head.writeUInt32LE(16, 16);
  head.writeUInt16LE(3, 20); head.writeUInt16LE(2, 22); head.writeUInt32LE(r.rate, 24); head.writeUInt32LE(r.rate * 8, 28);
  head.writeUInt16LE(8, 32); head.writeUInt16LE(32, 34); head.write('data', 36); head.writeUInt32LE(data.length, 40);
  fs.writeFileSync(out, Buffer.concat([head, data]));
  console.log(out);
} catch (e) { failed = true; console.log(String(e).slice(0, 2000)); }
finally { await browser.close(); await server.close(); fs.rmSync(cache, { recursive: true, force: true }); }
process.exit(failed ? 1 : 0);
