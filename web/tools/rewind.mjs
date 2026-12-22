/**
 * Checks looking back, without a renderer: node tools/rewind.mjs
 * Plays seconds of shooting, then winds through them at many speeds. Every picture must be the one that was shown, scars and all, and going on from any
 * moment must give the same world again. Prints how long the player waits and what the pictures weigh.
 */
import { build } from 'vite';
import { readFileSync } from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '../..'), read = (f) => readFileSync(path.join(root, f));
const [{ output: [{ code }] }] = await build({ configFile: false, logLevel: 'error', build: { write: false, target: 'esnext', lib: { entry: path.join(root, 'web/src/sim/engine.ts'), formats: ['es'] } } });
const { Engine } = await import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`);
globalThis.fetch = async (f) => new Response(read(f));
const room = JSON.parse(read('spec/room.json')), { shooter, people } = room.spawns;
const cast = [{ id: 'shooter', ...shooter, armed: 15 }, ...people.slice(0, 4).map((s, i) => ({ id: `p0${i + 1}`, ...s }))];
const e = await Engine.load({
  wasm: 'web/public/assets/sim.wasm', brain: 'web/public/assets/brain.bin', soft: 'web/public/assets/people/soft/', fields: ['web/public/assets/guns/pistol.field'], stands: [], settle: 1.2, materials: read('spec/materials.json').toString(), room: read('spec/room.json').toString(),
  people: cast.map(({ id, pos, yaw, armed }) => ({ id, def: read(`spec/people/${id}.json`).toString(), x: pos[0], y: pos[1], z: pos[2], yaw, armed })),
});

let n = 0, faults = 0, scars = [];
const fail = (t) => { faults++; if (faults < 12) console.log(`FAULT ${t}`); };
const ask = (move, deeds = [], overlay = false) => {
  const r = e.answer({ n: ++n, deeds, move, overlay, fine: true, spare: null });
  if (r.scars) scars = r.scars.map((s) => s.name);
  return { ...r, scarred: scars.join() };
};
/** Asks until it comes, with the work between two questions done, and gives the longest a player waited. */
const look = (tick, spacing, overlay = false) => {
  let asked = 0, longest = 0, r;
  for (;;) {
    const t = performance.now();
    r = ask({ look: tick, spacing }, [], overlay);
    longest = Math.max(longest, performance.now() - t); asked++;
    if (Math.abs(r.tick - tick) <= spacing / 2) break;
    if (asked > 3000) { fail(`never came to ${tick} at ${spacing}`); break; }
    for (const until = performance.now() + 10; performance.now() < until && e.idle(););
  }
  return { ...r, asked, longest };
};
const sum = (r, skip = []) => { let h = 0; const f = new Uint32Array(r.data), from = (i) => (i ? r.ends[i - 1] : 0); for (let i = 0; i < r.ends.length; i++) if (!skip.includes(i)) for (let k = from(i); k < r.ends[i]; k++) h = Math.imul(h ^ f[k], 0x01000193) ^ (h >>> 15); return h; };
const LIGHT = [11, 12, 17, 16];

const film = [];
const play = (pictures, step) => {
  for (let i = 0; i < pictures; i++) {
    const deeds = [[2, 0, 5, 1.4, 0.1 + 0.3 * Math.sin(film.length / 9), 1]];
    if (film.length % 14 === 6) deeds.push([3, 0, 1], [3, 0, 0]);
    const r = ask({ run: step }, deeds);
    film.push({ tick: r.tick, sum: sum(r), bare: sum(r, LIGHT), scarred: r.scarred, hash: e.hash, light: r.ends[11] - r.ends[10] });
  }
};
ask({ run: 0 });
play(90, 100); play(80, 20); play(60, 100);
console.log(`played ${film.length} pictures, ${film.at(-1).scarred.split(',').length} scars, ${film.filter((f) => f.light).length} pictures with a flash; kept ${e.reel.size.pictures} pictures, ${(e.reel.size.bytes / 2 ** 20).toFixed(0)} MB`);

const same = (r, f, how) => {
  if (r.tick !== f.tick) return;
  if (r.data && sum(r, LIGHT) !== f.bare) fail(`${how}: another picture at ${f.tick}`);
  if (r.scarred !== f.scarred) fail(`${how}: other scars at ${f.tick}`);
};
// Full speed, back: pictures as they were, with their light.
let worst = 0;
for (const f of film.slice(170).reverse()) { const r = look(f.tick, 100); worst = Math.max(worst, r.longest); same(r, f, 'back at full speed'); if (r.tick !== f.tick) fail(`full speed skipped ${f.tick}`); else if (r.data && f.light && r.ends[11] === r.ends[10]) fail(`no flash at ${f.tick}`); }
console.log(`back at full speed: longest wait ${worst.toFixed(1)} ms`);
// Through the part played slowly, at full speed and then a picture at a time, there and back.
const slow = film.slice(90, 170);
for (const [name, list, gap] of [['full speed through the slow part', slow.filter((_, i) => i % 5 === 4).reverse(), 100], ['slowly forward', slow, 20], ['slowly back', [...slow].reverse(), 20]]) {
  let asked = 0, longest = 0, lit = 0;
  for (const f of list) { const r = look(f.tick, gap); asked = Math.max(asked, r.asked); longest = Math.max(longest, r.longest); same(r, f, name); lit += r.data && r.ends[11] > r.ends[10] ? 1 : 0; }
  console.log(`${name}: longest wait ${longest.toFixed(1)} ms, at most ${asked} questions for a picture, ${lit} with a flash`);
}
// One base step at a time, and the overlay asked for afterwards.
let at = slow[40].tick, asked = 0;
for (let i = 0; i < 120; i++) { const r = look(at--, 1, i > 60); asked = Math.max(asked, r.asked); if (i > 60 && !r.overlay) fail('no overlay'); }
console.log(`single steps back: at most ${asked} questions for a picture`);
// Going on from the past, untouched, is the same story again.
const from = film[60];
look(from.tick, 100);
for (const f of film.slice(61, 90)) { const r = ask({ run: 100 }); if (e.hash !== f.hash) fail(`another world at ${f.tick}`); same(r, f, 'played again'); if (r.data && f.light && r.ends[11] === r.ends[10]) fail('no flash the second time'); }
look(film[20].tick, 100);
const r = ask({ run: 100 }, [[2, 0, -5, 1, 3, 1]]);
if (r.head !== r.tick || r.tick !== film[21].tick) fail('the old future is still there');
for (let i = 0; i < 30; i++) ask({ run: 100 });
if (look(film[45].tick, 100).tick !== film[45].tick) fail('cannot look back on the new past');
console.log(faults ? `${faults} faults` : 'no faults');
process.exit(faults ? 1 : 0);
