/** Plays the real app with a real pointer and keyboard and keeps a picture of each step: `node tools/play.mjs out [scale]`. Exits 1 on any error in the page. */
import { createServer } from 'vite';
import { createRequire } from 'node:module';
import { execSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

const { chromium } = createRequire(import.meta.url)(path.join(execSync('npm root -g').toString().trim(), 'playwright'));
const [out = '/tmp/play', scale = '0.5'] = process.argv.slice(2), port = 6000 + (process.pid % 2000);
mkdirSync(out, { recursive: true });
const server = await createServer({ root: path.resolve(import.meta.dirname, '..'), logLevel: 'error', cacheDir: `/tmp/vite-${port}`, server: { host: '127.0.0.1', port, hmr: false, watch: null } });
await server.listen();
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width: 960, height: 600 } });
let failed = 0;
page.on('console', (m) => { if (m.type() === 'error') { failed = 1; console.log(m.text().slice(0, 600)); } });
page.on('pageerror', (e) => { failed = 1; console.log(e.message, e.stack?.slice(0, 800)); });

const t0 = Date.now(), { mouse, keyboard } = page, wait = (s) => page.waitForTimeout(s * 1000);
const step = async (name, act) => { await act(); await page.screenshot({ path: `${out}/${name}.png` }); console.log(`${((Date.now() - t0) / 1000).toFixed(0)} s  ${name}`); };
const held = async (key, s) => { await keyboard.down(key); await wait(s); await keyboard.up(key); };
await step('0-card', () => page.goto(`http://127.0.0.1:${port}/?scale=${scale}`));
await step('1-open', async () => { await page.click('#card button', { timeout: 90000 }); await wait(2.5); });
await step('2-aim', async () => { await mouse.move(560, 300); await wait(4); });
await step('3-walk', () => held('KeyW', 3));
await step('4-fire', async () => { await keyboard.press('Digit4'); await mouse.down(); await wait(3); await mouse.up(); });
await step('5-forces', async () => { await keyboard.press('KeyO'); await wait(1.5); });
await step('6-back', async () => { await keyboard.press('KeyO'); await held('ArrowLeft', 3); });
await step('7-close', async () => { await mouse.wheel(0, -900); await wait(3); });
await browser.close(); await server.close();
process.exit(failed);
