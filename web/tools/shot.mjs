// node tools/shot.mjs out.png "view=wide&samples=8&scene=marks" [width height]
// Renders stills of the renderer's workbench page in Chromium with software WebGL.
//
// node tools/shot.mjs --serve [port] keeps one browser open. Runs then only cost the frames themselves:
//   curl -G localhost:5990/shot --data-urlencode out=/tmp/a.png --data-urlencode "q=view=wide" -d w=900 -d h=600
// Add -d fresh=1 after changing code, and page=assets=<url> or page=press to try other art or packed pictures.
import { createServer } from 'vite';
import { createRequire } from 'node:module';
import { execSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import http from 'node:http';
import path from 'node:path';
import fs from 'node:fs';

const require = createRequire(import.meta.url);
const loadPlaywright = () => {
  try { return require('playwright'); } catch {}
  return require(path.join(execSync('npm root -g').toString().trim(), 'playwright'));
};
const { chromium } = loadPlaywright();

async function studio() {
  const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'), cacheDir = `/tmp/vite-shot-${process.pid}`;
  const server = await createServer({ root, logLevel: 'silent', cacheDir, server: { host: '127.0.0.1', port: 5200 + (process.pid % 500), hmr: false, watch: null } });
  await server.listen();
  const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
  const page = await browser.newPage({ viewport: { width: 800, height: 560 }, deviceScaleFactor: 1 });
  let log = [], seen = new Set(), fail = () => {}, open = false;
  page.on('console', (m) => {
    let t = m.text();
    if (m.type() === 'debug' || t.includes('GPU stall')) return;
    if (t.includes('Shader Error')) t = `shader ${t.match(/Material Name: (.*)/)?.[1]}\n${t.split('\n').filter((l) => /ERROR|^>/.test(l)).slice(0, 12).join('\n')}`;
    if (!seen.has(t) && log.length < 40) log.push(`[${m.type()}] ${t.slice(0, 1500)}`);
    seen.add(t);
  });
  page.on('pageerror', (e) => fail(new Error(`page: ${e.message}\n${e.stack?.slice(0, 1200)}`)));
  return {
    async shoot(out, query, w, h, fresh, assets = '') {
      log = []; seen = new Set();
      const t0 = Date.now(), broke = new Promise((_, no) => { fail = no; }); broke.catch(() => {});
      try {
        await page.setViewportSize({ width: w, height: h });
        if (fresh || !open) {
          server.moduleGraph.invalidateAll();
          await page.goto(`${server.resolvedUrls.local[0]}render.html${assets && `?${assets}`}`, { waitUntil: 'commit' });
          open = true;
        }
        await Promise.race([broke, page.waitForFunction(() => window.shoot, null, { timeout: 60_000 })]);
        const list = await Promise.race([broke, page.evaluate((q) => window.shoot(q), query)]);
        fs.mkdirSync(path.dirname(out), { recursive: true });
        for (const s of list) {
          const file = list.length === 1 ? out : out.replace(/\.png$/, `-${s.name}.png`);
          fs.writeFileSync(file, Buffer.from(s.png.split(',')[1], 'base64'));
          log.push(file);
        }
      } catch (e) { open = false; log.push(`FAILED ${String(e).slice(0, 2000)}`); }
      log.push(`${((Date.now() - t0) / 1000).toFixed(1)} s`);
      return log.join('\n') + '\n';
    },
    async close() { await browser.close(); await server.close(); fs.rmSync(cacheDir, { recursive: true, force: true }); },
  };
}

const [first = '/tmp/render/shot.png', query = '', w = '1440', h = '900'] = process.argv.slice(2);
const s = await studio();
if (first === '--serve') {
  let queue = Promise.resolve();
  http.createServer((req, res) => {
    const p = new URL(req.url, 'http://x').searchParams;
    if (req.url.startsWith('/stop')) { res.end('bye\n'); void s.close().then(() => process.exit(0)); return; }
    queue = queue.then(async () => res.end(await s.shoot(p.get('out') ?? '/tmp/shot.png', p.get('q') ?? '', Number(p.get('w') ?? 800), Number(p.get('h') ?? 560), p.has('fresh'), p.get('page') ?? '')));
  }).listen(Number(query || 5990), '127.0.0.1');
} else {
  const log = await s.shoot(first, query, +w, +h, true);
  console.log(log);
  await s.close();
  process.exit(log.includes('FAILED') ? 1 : 0);
}
