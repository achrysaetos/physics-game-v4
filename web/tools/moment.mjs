// Plays a take without a browser and keeps what the renderer would be given, <ms>.bin, as `capture.mjs only=moment` does in seven times the time:
//   node tools/moment.mjs takes/breaks.mjs out/dir [wasm=file] [key=value ...]
import { createServer } from 'vite';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';
import fs from 'node:fs';

const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const [file, out, ...rest] = process.argv.slice(2);
if (!file || !out) { console.error('usage: node tools/moment.mjs take.mjs out/dir [key=value ...]'); process.exit(2); }
const { wasm = path.join(web, 'public/assets/sim.wasm'), ...own } = Object.fromEntries(rest.map((a) => [a.slice(0, a.indexOf('=')), a.slice(a.indexOf('=') + 1)]));
const made = (await import(pathToFileURL(path.resolve(file)))).default, take = typeof made === 'function' ? made(own) : made;
fs.mkdirSync(out, { recursive: true });

const base = pathToFileURL(path.join(web, 'public/assets/')).href;
globalThis.document = { baseURI: base };
globalThis.fetch = async (url, o) => {
  const f = String(url).endsWith('sim.wasm') ? path.resolve(wasm) : fileURLToPath(url);
  return fs.existsSync(f) ? new Response(o?.method === 'HEAD' ? null : fs.readFileSync(f)) : new Response(null, { status: 404 });
};
const server = await createServer({ root: web, logLevel: 'error', cacheDir: `/tmp/vite-moment-${process.pid}`, server: { middlewareMode: true, hmr: false, ws: false, watch: null }, optimizeDeps: { noDiscovery: true } });
const [{ Engine }, { Game }, { DO }] = await Promise.all(['engine', 'game', 'protocol'].map((n) => server.ssrLoadModule(`/src/sim/${n}.ts`)));
/** What worker.ts does, in this thread. */
globalThis.Worker = class {
  async postMessage(m) {
    try {
      if ('setup' in m) { const e = (this.engine = await Engine.load(m.setup)); this.onmessage({ data: { ready: { step: e.step, tick: e.tick, props: e.props(), segments: e.segments() } } }); }
      else this.onmessage({ data: { reply: this.engine.answer(m.ask) } });
    } catch (e) { this.onmessage({ data: { failed: e.stack } }); }
  }
  terminate() {}
};

let code = 0;
try {
  const t0 = performance.now(), game = await Game.start(base, take.people ?? null, take.settle ?? 1.2, take.people?.length === 0 ? null : 'brain.bin');
  await game.ask({ run: 0 });
  // As in studio.ts.
  const cues = take.acts.flatMap((a) => {
    const at = a.at ?? [], point = 'who' in at ? at.off ?? [0, 0, 0] : at, on = 'who' in at ? { on: { person: at.who, segment: at.seg } } : {};
    const deed = [DO[a.do], a.who ?? 0, ...(a.at ? point : []), ...(a.args ?? [])], list = [];
    for (let s = a.t; s <= (a.to ?? a.t) + 1e-9; s += 1 / 60) list.push({ after: Math.round(s / game.step), deed, ...on });
    return list;
  }).sort((a, b) => a.after - b.after);
  let at = 0, now;
  for (const t of times(take)) {
    const tick = Math.round(t / game.step), mine = [];
    while (cues.length && cues[0].after < tick) { const c = cues.shift(); mine.push({ ...c, after: Math.max(0, c.after - at) }); }
    now = await game.ask({ run: tick - at, cues: mine });
    at = tick;
    fs.writeFileSync(path.join(out, `${(t * 1000).toFixed(0)}.bin`), pack(now.frame));
  }
  const scars = now.frame.scars;
  console.log(`${((performance.now() - t0) / 1000).toFixed(1)} s, ${scars.length} scars, triangles ${scars.map((s) => s.index.length / 3).join(' ')}, ${now.frame.shards.length / 8} pieces, ${now.frame.grains.length / 8} grains`);
} catch (e) { console.error(`FAILED ${e.stack}`); code = 1; }
await server.close();
process.exit(code);

function times(t) {
  const list = [], every = typeof t.every === 'number' ? [[t.from, t.every]] : t.every;
  for (let x = t.from; x <= t.to + 1e-9; x += every.findLast((e) => e[0] <= x + 1e-9)[1]) list.push(x);
  return list;
}

/** The layout that `keep` in capture.mjs writes. */
function pack(frame) {
  const parts = [], seen = new Map(); let at = 0;
  const put = (a) => { if (!seen.has(a)) { seen.set(a, { $: a.constructor.name, at, n: a.length }); const b = Buffer.alloc(Math.ceil(a.byteLength / 8) * 8); b.set(new Uint8Array(a.buffer, a.byteOffset, a.byteLength)); parts.push(b); at += b.length; } return seen.get(a); };
  const head = Buffer.from(JSON.stringify(frame, (_, v) => (ArrayBuffer.isView(v) ? put(v) : v)));
  return Buffer.concat([Buffer.from(new Uint32Array([head.length, 0]).buffer), ...parts, head]);
}
