/** Plays the real app (or the one served at URL_) with a real pointer and keyboard and keeps a picture of each step: `node tools/play.mjs out [scale|auto]`; `auto` lets the renderer choose, as it does for a player. Exits 1 on any error in the page. */
import { createServer } from 'vite';
import { createRequire } from 'node:module';
import { execSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import path from 'node:path';

const { chromium } = createRequire(import.meta.url)(path.join(execSync('npm root -g').toString().trim(), 'playwright'));
const [out = '/tmp/play', scale = '0.5'] = process.argv.slice(2), port = 7200 + (process.pid % 700);
mkdirSync(out, { recursive: true });
const url = process.env.URL_, server = url ? { listen() {}, close() {} } : await createServer({ root: path.resolve(import.meta.dirname, '..'), logLevel: 'error', cacheDir: `/tmp/vite-${port}`, server: { host: '127.0.0.1', port, hmr: false, watch: null } });
await server.listen();
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width: 960, height: 600 } });
let failed = 0;
page.on('console', (m) => { if (m.type() === 'error') { failed = 1; console.log(m.text().slice(0, 600)); } });
page.on('pageerror', (e) => { failed = 1; console.log(e.message, e.stack?.slice(0, 800)); });

const t0 = Date.now(), { mouse, keyboard } = page, wait = (s) => page.waitForTimeout(s * 1000);
const step = async (name, act) => { await act(); await page.screenshot({ path: `${out}/${name}.png` }); console.log(`${((Date.now() - t0) / 1000).toFixed(0)} s  ${name}`); };
const held = async (key, s) => { await keyboard.down(key); await wait(s); await keyboard.up(key); };
await step('00-card', () => page.goto(`${url ?? `http://127.0.0.1:${port}/`}?longest=0.25${scale === 'auto' ? '' : `&scale=${scale}`}`));
await step('01-open', async () => { await page.click('#card button', { timeout: 400000 }); await wait(2.5); });
const steps = [
  ['aim', async () => { await mouse.move(560, 300); await wait(3); }],
  ['walk', () => held('KeyW', 4)],
  ['turn-back', () => held('KeyS', 4)],
  ['crouch', () => held('KeyC', 3)],
  ['fire', async () => { await mouse.down(); await wait(0.1); await mouse.up(); await wait(1); }],
  ['fire-slow', async () => { await keyboard.press('Digit4'); await mouse.down(); await wait(0.1); await mouse.up(); await wait(3); }],
  ['forces', async () => { await keyboard.press('KeyO'); await wait(1.5); }],
  ['back', () => held('ArrowLeft', 3)],
  ['step', async () => { await keyboard.press('KeyO'); for (let i = 0; i < 4; i++) { await keyboard.press('Comma'); await wait(0.5); } }],
  ['again', async () => { await keyboard.press('Digit1'); await keyboard.press('Space'); await wait(4); }],
  ['pull', async () => { await keyboard.down('KeyF'); await mouse.down(); await mouse.move(480, 380, { steps: 12 }); await wait(2); await mouse.up(); await keyboard.up('KeyF'); }],
  ['push', () => held('KeyV', 0.5)],
  ['turn', async () => { await mouse.down({ button: 'right' }); await mouse.move(700, 340, { steps: 10 }); await mouse.up({ button: 'right' }); await wait(1); }],
  ['reload', async () => { await keyboard.press('KeyR'); await wait(6); }],
  ['drop', async () => { await keyboard.press('KeyG'); await wait(4); }],
  ['reset', async () => { await keyboard.press('KeyN'); await wait(6); }],
  ['close', async () => { await mouse.move(480, 300); for (let i = 0; i < 4; i++) await mouse.wheel(0, -300); await wait(3); }],
  ['far', async () => { for (let i = 0; i < 12; i++) await mouse.wheel(0, 300); await wait(3); }],
];
for (const [i, [name, act]] of steps.entries()) await step(`${String(i + 2).padStart(2, '0')}-${name}`, act);
await browser.close(); await server.close();
process.exit(failed);
