/** Runs `?measure` here to see that it works: node tools/measure.mjs [seconds] [pictures] [WxH]. The times of a machine without a graphics card mean nothing. */
import { createServer } from 'vite';
import { createRequire } from 'node:module';
import { execSync } from 'node:child_process';
import path from 'node:path';

const { chromium } = createRequire(import.meta.url)(path.join(execSync('npm root -g').toString().trim(), 'playwright'));
const [seconds = '9', pictures = '3', size = '480x300'] = process.argv.slice(2), port = 7200 + (process.pid % 700), [width, height] = size.split('x').map(Number);
const server = await createServer({ root: path.resolve(import.meta.dirname, '..'), logLevel: 'error', cacheDir: `/tmp/vite-${port}`, server: { host: '127.0.0.1', port, hmr: false, watch: null } });
await server.listen();
const browser = await chromium.launch({ args: ['--use-gl=angle', '--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist'] });
const page = await browser.newPage({ viewport: { width, height } });
page.on('console', (m) => { if (m.type() === 'error') console.log(m.text().slice(0, 600)); });
page.on('pageerror', (e) => console.log(e.message, e.stack?.slice(0, 800)));
await page.goto(`http://127.0.0.1:${port}/?measure=${seconds}&pictures=${pictures}`);
await page.click('#card button');
await page.waitForSelector('#numbers', { timeout: 1_500_000 });
console.log(await page.textContent('#numbers'));
await page.screenshot({ path: '/tmp/measure.png' });
await browser.close(); await server.close();
