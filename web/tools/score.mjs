// Plays a scripted scene without a browser and renders what is heard. Nothing is drawn, so ten seconds take about as long.
//
// node tools/score.mjs takes/shoulder.mjs out/name [key=value ...]
//   speed=1       how fast time runs in the recording, 0.01 for 1/100. The take's own steps set it otherwise.
//   ear=x,y,z,fx,fy,fz   where the ears are and which way they face, in place of the take's camera
// A take with `areas` is played with those places open; its ears keep to the air round `by`, a point or someone, or else round what the camera looks at.
//   from= to= seed= raw=1 (pascal at the ears, nothing done to it) keep=1 (only the score); other keys go to the take
//
// Writes out/name.json, which sound/render_wav reads, and out/name.wav.
import { createServer } from 'vite';
import { execFileSync } from 'node:child_process';
import { fileURLToPath, pathToFileURL } from 'node:url';
import path from 'node:path';
import fs from 'node:fs';

const web = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..'), repo = path.dirname(web), read = (p) => fs.readFileSync(path.join(repo, p), 'utf8');
const [file, out, ...rest] = process.argv.slice(2);
if (!file || !out) { console.error('usage: node tools/score.mjs take.mjs out/name [key=value ...]'); process.exit(2); }
const { speed, ear, seed = '1', raw, keep, ...own } = Object.fromEntries(rest.map((a) => [a.slice(0, a.indexOf('=')), a.slice(a.indexOf('=') + 1)]));
const made = (await import(pathToFileURL(path.resolve(file)))).default, take = typeof made === 'function' ? made(own) : made;
for (const k of ['from', 'to']) if (own[k]) take[k] = Number(own[k]);

const vite = await createServer({ root: web, logLevel: 'error', cacheDir: `/tmp/vite-score-${process.pid}`, server: { middlewareMode: true, hmr: false, watch: null }, optimizeDeps: { noDiscovery: true } });
const [{ Engine }, { Crane }, { earPosition }, { DO }, { airOf }, { join }] = await Promise.all(['sim/engine', 'app/camera', 'audio/ears', 'sim/protocol', 'audio/areas', 'world/area'].map((m) => vite.ssrLoadModule(`/src/${m}.ts`)));
const asset = (p) => `data:application/octet-stream;base64,${fs.readFileSync(path.join(web, 'public/assets', p)).toString('base64')}`;
const room = JSON.parse(read('spec/room.json')), places = (take.areas ?? []).map((id) => `web/areas/${id}/area.json`), areas = places.map((p) => JSON.parse(read(p))), air = airOf(areas), { shooter, people } = areas.findLast((a) => a.spawns)?.spawns ?? room.spawns;
const spots = take.people ?? [{ id: 'shooter', at: shooter.pos, yaw: shooter.yaw, armed: 15 }, ...people.slice(0, 4).map((s, i) => ({ id: `p0${i + 1}`, at: s.pos, yaw: s.yaw }))];
const defs = spots.map((p) => read(`spec/people/${p.id}.json`)), builds = defs.map((d) => JSON.parse(d));
const engine = await Engine.load({
  wasm: asset('sim.wasm'), brain: asset('brain.bin'), soft: null, materials: read('spec/materials.json'), room: areas.length ? JSON.stringify(join(room, areas)) : read('spec/room.json'), settle: take.settle ?? 1.2, stands: take.stands ?? [],
  people: spots.map(({ id, at = [0, 0, 0], yaw = 0, limp, armed, untaught }, i) => ({ id, def: defs[i], x: at[0], y: at[1], z: at[2], yaw, limp, armed, untaught })),
});
const { step } = engine, begun = engine.tick, props = engine.props();
const cues = take.acts.flatMap((a) => {
  const at = a.at ?? [0, 0, 0], p = 'who' in at ? at.off ?? [0, 0, 0] : at, times = [a.t];
  const deed = [DO[a.do], a.who ?? 0, ...(a.at ? p : []), ...(a.args ?? [])], on = 'who' in at ? { on: { person: at.who, segment: at.seg } } : {};
  while (a.to !== undefined && times.at(-1) + 1 / 60 < a.to) times.push(times.at(-1) + 1 / 60);
  return times.map((s) => ({ after: Math.round(s / step), deed, ...on }));
}).sort((a, b) => a.after - b.after);

const events = [], VIEW = 12, crane = new Crane();
let bones, n = 0;
const run = (tick) => {
  const from = engine.tick - begun, mine = [];
  while (cues.length && cues[0].after < tick) { const c = cues.shift(); mine.push({ ...c, after: Math.max(0, c.after - from) }); }
  const r = engine.answer({ n: ++n, deeds: [], move: { run: tick - from, cues: mine }, overlay: false, spare: null }), view = (i) => new Float32Array(r.data, i ? r.ends[i - 1] * 4 : 0, r.ends[i] - (i ? r.ends[i - 1] : 0));
  const e = view(VIEW);
  bones = view(1);
  for (let k = 0; k + 16 <= e.length; k += 16) events.push([e[k], from * step + e[k + 1], ...e.slice(k + 2, k + 16)]);
};
const place = (p) => ('who' in p ? [0, 1, 2].map((j) => bones[(p.who * 22 + p.seg) * 7 + j] + (p.off?.[j] ?? 0)) : [...p]);
const listen = (t) => {
  if (ear) return ear.split(',').map(Number);
  let view = take.camera;
  if (Array.isArray(view)) {
    const k = Math.max(0, view.filter((p) => p.t <= t).length - 1), a = view[k], b = view[k + 1] ?? a;
    const u = b === a ? 0 : (t - a.t) / (b.t - a.t), s = Math.max(0, u * u * (3 - 2 * u)), mix = (x, y) => x + (y - x) * s, [pa, pb] = [place(a.at), place(b.at)];
    crane.set({ at: pa.map((x, j) => mix(x, pb[j])), yaw: mix(a.yaw, b.yaw), tilt: mix(a.tilt, b.tilt), tall: Math.exp(mix(Math.log(a.tall), Math.log(b.tall))) });
    view = crane.state();
  }
  return [...earPosition(view, room.size, air, take.by && place(take.by)), ...[0, 1, 2].map((j) => view.target[j] - view.position[j])];
};
const { from, to } = take, pace = speed ? [[0, +speed]] : null, FRAME = 1 / 60, scale = [], track = [];
const every = (t) => (typeof take.every === 'number' ? take.every : take.every.findLast((e) => e[0] <= t + 1e-9)[1]) * 60;
let heard = 0;
for (let t = from; t < to - 1e-9;) {
  run(Math.round(t / step));
  const s = pace ? pace[0][1] : every(t);
  if (!scale.length || Math.abs(scale.at(-1)[1] - s) > 1e-6) scale.push([heard, s]);
  track.push([heard, ...listen(t).map((x) => +x.toFixed(4))]);
  heard += FRAME;
  t += s * FRAME;
}
run(Math.round(to / step));
await vite.close();
fs.rmSync(`/tmp/vite-score-${process.pid}`, { recursive: true, force: true });

const sounds = new Map(['pistol', 'carbine', 'shotgun'].filter((g) => fs.existsSync(path.join(repo, `spec/${g}.json`))).flatMap((g) => JSON.parse(read(`spec/${g}.json`)).sounds).map((s) => [s.id, s.name]));
const doc = {
  room: path.join(repo, 'spec/room.json'), ...(places.length ? { areas: places.map((p) => path.join(repo, p)) } : {}), listener: track, people: builds.map((b, id) => ({ id, height: b.height, mass: b.mass, female: b.sex === 'f' })), props,
  gun_sounds: Array.from({ length: Math.max(...sounds.keys()) + 1 }, (_, i) => sounds.get(i) ?? ''), seed: +seed, scale, duration: heard, ...(raw ? { raw: true } : {}),
  events: events.filter((e) => e[1] >= from).map((e) => [e[0], e[1] - from, ...e.slice(2)]),
};
fs.mkdirSync(path.dirname(path.resolve(out)), { recursive: true });
fs.writeFileSync(`${out}.json`, JSON.stringify(doc));
if (!keep) execFileSync('cargo', ['run', '-q', '--profile', 'quick', '--bin', 'render_wav', '--', path.resolve(`${out}.json`), path.resolve(`${out}.wav`)], { cwd: path.join(repo, 'sound'), stdio: 'inherit' });
console.log(`${out}: ${doc.events.length} events, ${heard.toFixed(1)} s`);
