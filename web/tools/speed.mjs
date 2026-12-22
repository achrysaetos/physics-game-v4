/**
 * How long the browser's simulation takes for one picture at 60 a second, without the renderer:
 * node tools/speed.mjs [scene ...]     scenes: quiet, panic, stroll (a magazine while walking to and fro, the last of it through the glass partition), floor (ten bodies and 500 cases), spill (the box of screws swept off the bench)
 * BARE=1 leaves clothes and flesh stiff, to see what they cost. NEAR=1 lays the skin of the hands point by point, as for a camera close to them.
 */
import { readFileSync } from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '../..'), read = (f) => readFileSync(path.join(root, f));
const x = (await WebAssembly.instantiate(readFileSync(process.env.WASM ?? path.join(root, 'web/public/assets/sim.wasm')), {})).instance.exports;
const lend = (b, use) => { const p = x.sim_alloc(b.length); new Uint8Array(x.memory.buffer, p, b.length).set(b); try { return use(p, b.length); } finally { x.sim_dealloc(p, b.length); } };
const brain = read('web/public/assets/brain.bin'), room = JSON.parse(read('spec/room.json')), { shooter, people } = room.spawns;
const DT = 1 / 60;

function open(cast, armed = true) {
  const w = lend(read('spec/materials.json'), (m, mn) => lend(read('spec/room.json'), (r, rn) => x.sim_new(m, mn, r, rn, 0)));
  if (!process.env.BARE) lend(read('web/public/assets/guns/pistol.field'), (b, n) => x.sim_gun_field(w, 0, b, n));
  for (const c of cast) {
    const i = lend(read(`spec/people/${c.id}.json`), (d, n) => x.sim_add_person(w, d, n, 0, ...c.at, c.yaw));
    lend(brain, (b, n) => x.sim_person_brain(w, i, b, n));
    if (!process.env.BARE) for (const k of ['cage', 'flesh']) lend(read(`web/public/assets/people/soft/${c.id}.${k}`), (b, n) => x.sim_person_soft(w, i, b, n));
    if (c.limp) x.sim_person_tone(w, i, 0);
  }
  if (armed) x.sim_arm(w, 0, 15, 0);
  const n = Math.round(DT / x.sim_dt(w)), p = x.play_new(w, 1.2);
  return { p, step() { const t = performance.now(); x.play_run(p, n); x.play_view(p, +!!process.env.NEAR); return performance.now() - t; } };
}
const all = [{ id: 'shooter', at: shooter.pos, yaw: shooter.yaw }, ...people.slice(0, 4).map((s, i) => ({ id: `p0${i + 1}`, at: s.pos, yaw: s.yaw }))];
const time = (g, s, act = () => {}) => Array.from({ length: Math.round(s / DT) }, (_, k) => { act(k * DT, k); return g.step(); });
const say = (name, ms) => { const s = [...ms].sort((a, b) => a - b), at = (q) => s[Math.min(s.length - 1, Math.floor(q * s.length))].toFixed(1).padStart(6); console.log(`${name.padEnd(28)} middle ${at(0.5)} ms   one in ten ${at(0.9)}   one in a hundred ${at(0.99)}   worst ${at(1)}`); };

const scenes = {
  quiet() { say('five standing', time(open(all), 4)); },
  panic() {
    const g = open(all), at = new Set([30, 50, 90, 110, 130, 150]);
    const ms = time(g, 8, (t, k) => { x.play_input(g.p, 2, 0, 5.6, 1.5, t < 2 ? -1.3 : -0.2, 1, 0, 0); if (at.has(k)) x.play_input(g.p, 3, 0, 1, 0, 0, 0, 0, 0); if (at.has(k - 6)) x.play_input(g.p, 3, 0, 0, 0, 0, 0, 0, 0); });
    for (let s = 0; s < 8; s += 2) say(`under fire, ${s} to ${s + 2} s`, ms.slice(s * 60, s * 60 + 120));
  },
  stroll() {
    const g = open(all), a = Math.PI - 0.3, shot = (k) => k >= 30 && k < 30 + 26 * 16 && (k - 30) % 26;
    const ms = time(g, 9, (t, k) => {
      const v = (Math.floor(t / 1.7) % 2 ? -1.5 : 1.5), aim = t < 4 ? [4.8, 1.3, 0.1] : [-3, 1.3, 2.7];
      x.play_input(g.p, 2, 0, ...aim, 1, 0, 0);
      x.play_input(g.p, 1, 0, Math.sin(a) * v, Math.cos(a) * v, Math.PI / 2, 0, 0, 0);
      if (shot(k) === 0) x.play_input(g.p, 3, 0, 1, 0, 0, 0, 0, 0);
      if (shot(k) === 6) x.play_input(g.p, 3, 0, 0, 0, 0, 0, 0, 0);
    });
    for (let s = 0; s < 9; s++) say(`walking and firing, ${s} to ${s + 1} s`, ms.slice(s * 60, s * 60 + 60));
  },
  spill() {
    const g = open(all.slice(0, 2)), k = room.props.findIndex((p) => p.id === 'screw_box'), [bx, by, bz] = room.props[k].pos, body = 1 + k;
    const ms = time(g, 5, (t, n) => {
      if (n === 6) x.play_input(g.p, 6, body, bx, by + 0.04, bz + 0.05, 60, 0, 0);
      else if (n > 6 && n <= 24) { const u = (n - 6) / 18; x.play_input(g.p, 7, bx + 0.12 * u, by + 0.02, bz + 0.05 - 0.45 * u, 0, 0, 0, 0); }
      else if (n === 25) x.play_input(g.p, 8, 0, 0, 0, 0, 0, 0, 0);
    });
    for (let s = 0; s < 5; s++) say(`screws, ${s} to ${s + 1} s`, ms.slice(s * 60, s * 60 + 60));
  },
  floor() {
    const g = open(Array.from({ length: 10 }, (_, i) => ({ id: ['p01', 'p02', 'p03', 'p04'][i % 4], at: [-3.5 + (i % 5) * 1.3, 0, -1.6 + Math.floor(i / 5) * 1.6], yaw: i, limp: true })), false);
    x.play_input(g.p, 16, 500, -4.6, 0.05, -2.6, 1.8, 0.4, 2);
    const ms = time(g, 8);
    for (let s = 0; s < 8; s += 2) say(`ten limp, 500 cases, ${s} to ${s + 2} s`, ms.slice(s * 60, s * 60 + 120));
  },
};
for (const s of process.argv.length > 2 ? process.argv.slice(2) : Object.keys(scenes)) { scenes[s](); console.log(`${''.padEnd(28)} memory ${(x.memory.buffer.byteLength / 2 ** 20).toFixed(0)} MB`); }
