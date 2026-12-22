/**
 * Checks the camera without a renderer: node tools/crane.mjs
 * A simple room, people as balls, and a hand that zooms, turns, moves the view and walks from every side. What the pointer is on must stay there, the
 * shooter must stay in the picture, and the lens above the floor.
 */
import { build } from 'vite';
import { readFileSync } from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '../..');
const load = async (entry) => {
  const [{ output: [{ code }] }] = await build({ configFile: false, logLevel: 'error', build: { write: false, target: 'esnext', lib: { entry: path.join(root, 'web/src/app', entry), formats: ['es'] } } });
  return import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`);
};
const { Crane, CLOSE } = await load('camera.ts'), { seen, sight, sub, dot, length } = await load('space.ts');
const { size, spawns } = JSON.parse(readFileSync(path.join(root, 'spec/room.json')));
const chest = ([x, y, z]) => [x, y + 1.25, z], men = spawns.people.map((p) => chest(p.pos)), DT = 1 / 60;

class Rig {
  crane = new Crane(); pointer = [0.5, 0.5]; self = chest(spawns.shooter.pos); stride = [0, 0]; close = null; turning = false;
  constructor(aspect) { this.aspect = aspect; this.view = this.crane.state(); this.run(3); }
  /** What the pointer is on: a man, or the floor and the walls that stand. */
  get under() {
    const s = sight(this.view, ...this.pointer, this.aspect);
    let best = { t: Infinity };
    const take = (t, normal) => { if (t > 0 && t < best.t) best = { t, normal, point: s.from.map((v, i) => v + s.way[i] * t) }; };
    for (const m of [...men, this.self]) { const d = sub(m, s.from), t = dot(d, s.way); if (length(d) ** 2 - t * t < 0.22 ** 2) take(t - 0.1, [0, 0, 1]); }
    for (const [axis, side] of [[0, 1], [0, -1], [2, 1], [2, -1]]) if (s.way[axis] * side > 0) take((side * size[axis] / 2 - s.from[axis]) / s.way[axis], [axis ? 0 : -side, 0, axis ? -side : 0]);
    if (s.way[1] < 0) take(-s.from[1] / s.way[1], [0, 1, 0]);
    return best.point ? best : null;
  }
  step() {
    const u = this.under, a = this.crane.ahead, [r, f] = this.stride, walking = r !== 0 || f !== 0, wanted = this.crane.goal;
    for (const [i, v] of [[0, Math.sin(a) * f - Math.cos(a) * r], [2, Math.cos(a) * f + Math.sin(a) * r]]) this.self[i] = Math.min(size[i] / 2 - 0.4, Math.max(0.4 - size[i] / 2, this.self[i] + v * 1.45 * DT));
    if (wanted > CLOSE || walking) this.close = null;
    this.view = this.crane.update(DT, { aspect: this.aspect, room: size, pointer: this.pointer, under: u?.point ?? null, level: (u?.normal[1] ?? 1) > 0.7, self: this.self, walking, ride: this.close, centre: false, turning: this.turning });
  }
  run(s) { for (let i = 0; i < Math.round(s / DT); i++) this.step(); }
  zoom(notches) { for (let i = 0; i < Math.abs(notches); i++) { this.crane.zoom(0.16 * Math.sign(notches)); this.run(0.07); } this.run(0.8); }
  at(p) { return seen(this.view, p, this.aspect); }
  /** How far a place is from the middle: 1 is the edge of the picture. */
  out(p) { return Math.max(...this.at(p).map((v) => Math.abs(v - 0.5) * 2)); }
  slip(p) { const [x, y] = this.at(p); return Math.hypot((x - this.pointer[0]) * this.aspect, y - this.pointer[1]); }
}
let faults = 0;
const worst = (name, most, found, unit = '') => {
  const [v, how] = found.reduce((a, b) => (b[0] > a[0] || Number.isNaN(b[0]) ? b : a));
  if (!(v <= most)) faults++;
  console.log(`${v <= most ? 'good ' : 'FAULT'} ${name}: at most ${v.toFixed(3)}${unit}, ${how}`);
};
const SIDES = Array.from({ length: 8 }, (_, i) => -0.3 + (i * Math.PI) / 4), SHAPES = [1.6, 16 / 9, 2.4, 1];
const every = (f) => SHAPES.flatMap((aspect) => SIDES.flatMap((yaw) => f(aspect, yaw).map(([v, how]) => [v, `${how} (${aspect.toFixed(1)}:1 from ${yaw.toFixed(1)})`])));
const rig = (aspect, yaw, tall = 7, tilt = 0.6, at = [-0.2, 1, 0.2]) => { const r = new Rig(aspect); r.crane.set({ at, yaw, tilt, tall }); r.run(0.5); return r; };

worst('zooming in from the whole room, a man slips from under the pointer by', 0.03, every((aspect, yaw) => men.flatMap((m, i) => {
  const r = rig(aspect, yaw); r.zoom(6);
  r.pointer = r.at(m); r.run(0.5); r.pointer = r.at(m); r.run(0.5);
  if (r.out(m) > 1 || length(sub(r.under.point, m)) > 0.3) return [];
  const on = r.under.point; r.zoom(-14);
  return [[r.slip(on), `man ${i + 1}, ${r.crane.tall.toFixed(2)} m high`]];
})), ' of the height');
worst('he walks 4 s and gets from the middle as far as', 0.97, every((aspect, yaw) => [1, 2, 4, 6].flatMap((notches) => [[1, 0], [-1, 0], [0, 1], [0, -1]].flatMap((stride) => [0, 0.4].map((turn) => {
  const r = rig(aspect, yaw); r.self = [0, 1.25, 0]; r.pointer = r.at(r.self); r.zoom(-notches); r.pointer = [0.5, 0.5]; r.stride = stride;
  let out = 0;
  for (let i = 0; i < 240; i++) { if (turn) r.crane.orbit(-turn * DT, 0); r.turning = turn > 0; r.step(); if (i > 60) out = Math.max(out, r.out(r.self)); }
  return [out, `${notches} notches in, walking ${stride}${turn ? ' while the view turns' : ''}`];
})))), ' of the way to the edge');
worst('after looking closely at a man, walking and a turn of 40 degrees, he is out by', 0.97, every((aspect, yaw) => men.slice(0, 2).map((m, i) => {
  const r = rig(aspect, yaw); r.pointer = r.at(m); r.zoom(-14); r.pointer = [0.5, 0.5]; r.stride = [1, 0]; r.run(2); r.stride = [0, 0]; r.turning = true;
  for (let k = 0; k < 40; k++) { r.crane.orbit(-0.0175, 0); r.step(); }
  return [r.out(r.self), `man ${i + 1}`];
})), ' of the way to the edge');
worst('the view moved over the floor by hand, close up, slips by', 0.12, every((aspect, yaw) => [[0, 1], [0, -1], [1, 0]].map(([dx, dy]) => {
  const r = rig(aspect, yaw, 0.9, 0.6, [0, 0, 0]);
  r.turning = true;
  let slip = 0;
  for (let k = 0; k < 8; k++) {
    r.pointer = [0.5 - dx * 0.2, 0.5 - dy * 0.2];
    r.run(0.1);
    const on = r.under.point;
    for (let i = 0; i < 20; i++) { r.pointer = [r.pointer[0] + (dx * 0.02) / aspect, r.pointer[1] + dy * 0.02]; r.crane.pan(dx * 0.02, dy * 0.02); r.step(); }
    if (Math.max(Math.abs(on[0]) / size[0], Math.abs(on[2]) / size[2]) < 0.3 && on[1] < 0.1) slip = Math.max(slip, r.slip(on));
  }
  return [slip, `towards ${dx} ${dy}`];
})), ' of the height');

worst('after a close look at a man and out again from elsewhere, the picture shows the room larger or smaller than it should by', 0.3, every((aspect, yaw) => men.map((m, i) => {
  const r = rig(aspect, yaw); r.pointer = r.at(m); r.zoom(-22); r.pointer = [0.75, 0.7]; r.run(0.5); r.zoom(30);
  const { position: p, target: t } = r.view, ahead = sub(t, p), n = length(ahead);
  return [Math.abs(Math.log(-dot(p, ahead) / n / n)), `man ${i + 1}, ${r.crane.tall.toFixed(1)} m high`];
})), ' (as a logarithm)');

let seed = 7;
const random = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
const low = [], jump = [];
for (const aspect of SHAPES) {
  const r = rig(aspect, 0);
  for (let i = 0; i < 6000; i++) {
    const k = Math.floor(random() * 40);
    r.turning = k < 4;
    if (k < 3) r.crane.orbit(random() - 0.5, random() - 0.5); else if (k < 6) r.crane.pan(random() * 0.4 - 0.2, random() * 0.4 - 0.2);
    else if (k < 14) r.crane.zoom(random() * 0.8 - 0.4); else if (k < 15) r.stride = [Math.sign(random() - 0.6), Math.sign(random() - 0.6)]; else if (k < 18) r.stride = [0, 0]; else if (k < 20) r.pointer = [random(), random()];
    if (k === 20) { const u = r.under; r.close = u && r.crane.goal < CLOSE ? u.point : null; }
    r.step();
    low.push([-r.view.position[1], `step ${i}`]);
    jump.push([[...r.view.position, ...r.view.target, r.view.focus].every(Number.isFinite) ? 0 : NaN, `step ${i}`]);
  }
}
worst('whatever is done, the lens is under the floor by', -0.02, low, ' m');
worst('numbers that are none', 0, jump);
process.exit(faults ? 1 : 0);
