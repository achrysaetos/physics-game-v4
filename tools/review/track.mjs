// track.mjs TAKE OUT.json [key=value]: plays a take without pictures at 240 a second, keeps bones, props, guns, events.
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
const root = path.resolve(import.meta.dirname, '../..'), read = (f) => readFileSync(path.join(root, f));
const DO = { walk: 1, aim: 2, trigger: 3, reload: 4, drop: 5, grab: 6, haul: 7, release: 8, shove: 9, steady: 11, shot: 100 };
const VIEW = ['bodies', 'bones', 'fingers', 'face', 'wounds', 'guns', 'rounds', 'bullets', 'shards', 'marks', 'grains', 'light', 'events', 'panes', 'air', 'ids', 'clouds', 'glow', 'soft'];
const [file, out, ...rest] = process.argv.slice(2), own = Object.fromEntries(rest.map((a) => [a.slice(0, a.indexOf('=')), a.slice(a.indexOf('=') + 1)]));
const made = (await import(pathToFileURL(path.resolve(file)))).default, take = typeof made === 'function' ? made(own) : made;
const x = (await WebAssembly.instantiate(read('web/public/assets/sim.wasm'), {})).instance.exports;
const lend = (b, use) => { const p = x.sim_alloc(b.length); new Uint8Array(x.memory.buffer, p, b.length).set(b); try { return use(p, b.length); } finally { x.sim_dealloc(p, b.length); } };
const room = JSON.parse(read('spec/room.json')), sp = room.spawns;
const people = take.people ?? [{ id: 'shooter', at: sp.shooter.pos, yaw: sp.shooter.yaw, armed: 15 }, ...sp.people.slice(0, 4).map((s, i) => ({ id: `p0${i + 1}`, at: s.pos, yaw: s.yaw }))];
const w = lend(read('spec/materials.json'), (m, mn) => lend(read('spec/room.json'), (r, rn) => x.sim_new(m, mn, r, rn, 0)));
for (const c of people) {
  const at = c.at ?? [0, 0, 0], i = lend(read(`spec/people/${c.id}.json`), (d, n) => x.sim_add_person(w, d, n, 0, ...at, c.yaw ?? 0));
  if (!c.untaught) lend(read('web/public/assets/brain.bin'), (b, n) => x.sim_person_brain(w, i, b, n));
  lend(read(`web/public/assets/people/soft/${c.id}.cage`), (b, n) => x.sim_person_soft(w, i, b, n));
  if (c.limp) x.sim_person_tone(w, i, 0);
  if (c.armed !== undefined) x.sim_arm(w, i, c.armed, 0);
}
const step = x.sim_dt(w), p = x.play_new(w, take.settle ?? 1.2), AGAIN = 1 / 60;
const cues = take.acts.flatMap((a) => {
  const at = a.at ?? [0, 0, 0], q = 'who' in at ? at.off ?? [0, 0, 0] : at, deed = [DO[a.do], a.who ?? 0, ...(a.at ? q : []), ...(a.args ?? [])], times = [a.t];
  while (a.to !== undefined && times.at(-1) + AGAIN < a.to) times.push(times.at(-1) + AGAIN);
  return times.map((s) => ({ after: Math.round(s / step), deed, on: 'who' in at ? at : null }));
}).sort((a, b) => a.after - b.after);
const act = ({ deed, on }) => {
  const d = [...deed];
  if (on) { if (d[0] === DO.shove || d[0] === DO.grab) d[1] = x.play_body(p, on.who, on.seg); for (let k = 0; k < 3; k++) d[2 + k] = (d[2 + k] ?? 0) + x.play_where(p, on.who, on.seg, k); }
  x.play_input(p, ...Array.from({ length: 8 }, (_, k) => d[k] ?? 0));
};
const view = (n) => { const i = VIEW.indexOf(n); return Array.from(new Float32Array(x.memory.buffer, x.play_ptr(p, i), x.play_len(p, i))); };
const HZ = +(process.env.HZ ?? 240), frames = [], events = [], rnd = (a) => a.map((v) => Math.round(v * 1e5) / 1e5);
let done = 0; const to = take.to, from = Math.max(0, take.from - 0.5);
for (let k = 0; k / HZ <= to; k++) {
  const tick = Math.round(k / HZ / step);
  while (cues.length && cues[0].after < tick) { const c = cues.shift(); if (c.after > done) { x.play_run(p, c.after - done); done = c.after; } act(c); }
  if (tick > done) { x.play_run(p, tick - done); done = tick; }
  x.play_view(p);
  const e = view('events'); for (let j = 0; j + 16 <= e.length; j += 16) events.push([e[j], +(k / HZ + e[j + 1]).toFixed(5), ...rnd(e.slice(j + 2, j + 16))]);
  if (k / HZ >= from) frames.push({ t: k / HZ, bones: rnd(view('bones')), face: rnd(view('face')), ...(process.env.GUNS ? { guns: rnd(view("guns")), rounds: rnd(view("rounds")) } : {}), ...(process.env.PROPS ? { bodies: rnd(view('bodies')), rounds: rnd(view('rounds')) } : {}) });
}
writeFileSync(out, JSON.stringify({ people: people.map((c) => c.id), frames, events, hash: [1, 0].map((h) => x.play_hash(p, h).toString(16).padStart(8, '0')).join('') }));
console.log(out, frames.length, 'moments', events.length, 'events', 'hash', [1, 0].map((h) => x.play_hash(p, h).toString(16).padStart(8, '0')).join(''));
