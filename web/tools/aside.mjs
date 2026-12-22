/**
 * Checks what gets out of the way of people who are watched, without a renderer: node tools/aside.mjs
 * People are shot and fall among the furniture while many lenses look on. Things that stand on each other must go together, down to the floor, and not
 * bob; no wall may stand between a lens and what it looks at, however near the lens is to the wall; nothing may go from under a person or from the hand; and whoever was hit last is watched, for a while, also when time is wound back.
 */
import { build } from 'vite';
import { readFileSync } from 'node:fs';
import path from 'node:path';

const root = path.resolve(import.meta.dirname, '../..'), read = (f) => readFileSync(path.join(root, f));
const load = async (entry) => {
  const [{ output: [{ code }] }] = await build({ configFile: false, logLevel: 'error', build: { write: false, target: 'esnext', lib: { entry: path.join(root, 'web/src', entry), formats: ['es'] } } });
  return import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`);
};
const { Engine } = await load('sim/engine.ts'), { Aside } = await load('render/aside.ts'), { Watch } = await load('app/watch.ts'), { between, wallsGone } = await load('render/cutaway.ts');
globalThis.fetch = async (f) => new Response(read(f));
const room = JSON.parse(read('spec/room.json')), world = { room, bodyMeshes: room.props.map((p) => p.mesh) }, place = (id) => room.props.findIndex((p) => p.id === id);
const DT = 1 / 60, ME = { id: 'shooter', at: [-4.6, 0, 0.1], yaw: Math.PI / 2, armed: 15 };
let faults = 0;
const say = (ok, text) => { if (!ok) faults++; console.log(`${ok ? 'good ' : 'FAULT'} ${text}`); };

async function open(cast) {
  const e = await Engine.load({
    wasm: 'web/public/assets/sim.wasm', brain: 'web/public/assets/brain.bin', soft: 'web/public/assets/people/soft/', settle: 1.2, materials: read('spec/materials.json').toString(), room: read('spec/room.json').toString(),
    stands: [], fields: [], people: cast.map(({ id, at, yaw, armed }) => ({ id, def: read(`spec/people/${id}.json`).toString(), x: at[0], y: at[1], z: at[2], yaw, armed })),
  });
  let n = 0;
  return (move, deeds = []) => {
    const r = e.answer({ n: ++n, deeds, move, overlay: false, spare: null }), f = new Float32Array(r.data), view = (i) => f.slice(i ? r.ends[i - 1] : 0, r.ends[i]), bones = view(1), wounds = view(4);
    const people = cast.map((_, i) => { const mine = []; for (let k = 0; k < wounds.length; k += 13) if (wounds[k] === i) mine.push(...wounds.subarray(k + 1, k + 13)); return { bones: bones.subarray(i * 154, i * 154 + 154), wounds: new Float32Array(mine) }; });
    return { tick: r.tick, head: r.head, ids: view(15), frame: { bodies: view(0), people, dt: r.span / 6000 } };
  };
}
const lens = (yaw, tilt, tall = 7, at = [-0.2, 1, 0.2]) => {
  const c = Math.cos(tilt), way = [-c * Math.sin(yaw), -Math.sin(tilt), -c * Math.cos(yaw)], r = tall / 2 / Math.tan((13 * Math.PI) / 360);
  return { from: at.map((v, i) => v - way[i] * r), way };
};
const { Box3, Vector3 } = await import('three');
const eye = (l) => new Vector3(...l.from);
const missing = (a, p, below = 0) => { const { uGoneAt: { value: at }, uGoneSize: { value: size }, uGoneN: { value: n } } = a.uniforms; for (let i = 0; i < n; i++) { const dx = p[0] - at[i].x, dz = p[2] - at[i].y; if (p[1] > size[i].z && p[1] < size[i].w - below && Math.abs(at[i].z * dx + at[i].w * dz) < size[i].x && Math.abs(at[i].z * dz - at[i].w * dx) < size[i].y) return true; } return false; };
const fresh = () => { const a = new Aside(); a.setWorld(world); return a; };
const middle = (m, id, up = 0) => { const o = place(id) * 8; return [m.frame.bodies[o + 1], m.frame.bodies[o + 2] + up, m.frame.bodies[o + 3]]; };
/** A shot from outside the gun: from where, which way. */
const shot = (from, way) => [100, 0, ...from, ...way];

for (const [x, z, what] of [[5, 0.7, 'the bench'], [-0.6, 1.3, 'the table'], [0.4, 1.3, 'the end of the table'], [4.7, 0.8, 'the bench, further left']]) {
  const ask = await open([ME, { id: 'p02', at: [x, 0, z], yaw: 0 }]), views = Array.from({ length: 24 }, (_, i) => ({ yaw: -0.3 + (i >> 1) * Math.PI / 6, tilt: [0.25, 0.6][i & 1], a: fresh(), was: new Map(), turns: new Map() }));
  let m = ask({ run: 0 }), worst = { n: 0 }, apart = 0, holes = 0, away = 0, cost = 0;
  for (let k = 0; k < 420; k++) {
    m = ask({ run: 100 }, [30, 45, 60, 80].includes(k) ? [shot([x - 1.5, 1.2, z - 0.2], [1, k === 80 ? -0.3 : 0, 0.13])] : []);
    const t = performance.now();
    for (const v of views) v.a.update(eye(lens(v.yaw, v.tilt)), [0, 1], m.frame, -1, DT);
    cost += performance.now() - t;
    for (const v of views) for (const id of ['bench', 'ply_sheet', 'sawhorse_0', 'sawhorse_1', 'stool', 'cable_reel', 'toolbox']) {
      const out = missing(v.a, middle(m, id, 0.09)), s = v.was.get(id) ?? false;
      if (out !== s) { v.was.set(id, out); const n = (v.turns.get(id) ?? 0) + 1; v.turns.set(id, n); if (n > worst.n) worst = { n, id, yaw: v.yaw, tilt: v.tilt }; }
    }
  }
  const o = place('ply_sheet'), flat = m.frame.bodies[o * 8 + 2] > 0.7;
  for (const v of views) {
    const [sheet, ...horses] = ['ply_sheet', 'sawhorse_0', 'sawhorse_1'].map((id) => missing(v.a, middle(m, id, id === 'ply_sheet' ? 0 : 0.4)));
    if (sheet) away++;
    if (flat && horses.some((h) => h !== sheet)) apart++;
    if (flat && sheet && [[-1, 0], [1, 0], [0, 0.4], [0, -0.4]].some(([a, b]) => !missing(v.a, [m.frame.bodies[o * 8 + 1] + a, 0.5, m.frame.bodies[o * 8 + 3] + b]))) holes++;
  }
  say(worst.n <= 2, `a man falls by ${what}: things go and come at most ${worst.n} times in 7 s${worst.n > 2 ? ` (${worst.id}, yaw ${worst.yaw.toFixed(2)}, tilt ${worst.tilt})` : ''}, ${(cost / 420 / 24).toFixed(2)} ms a picture`);
  if (!what.includes('bench')) say(away > 0 && !apart && !holes, `the table goes in ${away} of 24 views, whole: in ${apart} without its legs, in ${holes} with a hole in it`);
}

{
  const ask = await open([ME, { id: 'p02', at: [5, 0, 0.7], yaw: Math.PI }]), a = fresh(), l = eye(lens(-0.3, 0.6)), reel = place('cable_reel');
  let m = ask({ run: 0 });
  for (let k = 0; k < 300; k++) { m = ask({ run: 100 }, [30, 45, 60].includes(k) ? [shot([m.frame.people[1].bones[0], 1.2, m.frame.people[1].bones[2] - 0.8], [0, 0, 1])] : []); a.update(l, [0, 1], m.frame, -1, DT); }
  const gone = missing(a, middle(m, 'bench', 0.5));
  const from = middle(m, 'cable_reel', 0.3), to = [5, 1.25, 1.5];
  m = ask({ run: 100 }, [[6, m.ids[reel], ...from, 1400]]);
  let lost = 0;
  for (let k = 0; k < 200; k++) {
    const u = Math.min(1, k / 150);
    m = ask({ run: 100 }, [[7, from[0] + (to[0] - from[0]) * u, from[1] + (to[1] - from[1]) * Math.min(1, u * 3), from[2] + (to[2] - from[2]) * u]]);
    a.update(l, [0, 1], m.frame, reel, DT);
    if (a.uniforms.uInHand.value !== reel) lost++;
  }
  say(gone && !lost && !missing(a, middle(m, 'bench', 0.5)), `the bench is ${gone ? 'gone' : 'there'} for the man behind it, and stands again under what the hand holds over it, at ${middle(m, 'cable_reel').map((v) => v.toFixed(1)).join(' ')}`);
  a.forget(); a.update(l, [0], m.frame, -1, DT);
  say(!missing(a, middle(m, 'bench', 0.5)), 'a new game starts with everything there');
}

{
  const ask = await open([ME, { id: 'p02', at: [-0.55, 0.8, 2.36], yaw: 0 }]), views = Array.from({ length: 16 }, (_, i) => ({ yaw: i * Math.PI / 8, a: fresh() }));
  let m = ask({ run: 0 });
  for (let k = 0; k < 360; k++) { m = ask({ run: 100 }, [10, 20, 30].includes(k) ? [shot([m.frame.people[1].bones[0], 1.9 - k / 60, m.frame.people[1].bones[2] - 0.8], [0, 0, 1])] : []); for (const v of views) v.a.update(eye(lens(v.yaw, 0.6)), [0, 1], m.frame, -1, DT); }
  const b = m.frame.people[1].bones, high = Math.max(b[22], b[36]), away = views.filter((v) => missing(v.a, [b[35 + 0], b[36] - 0.1, b[37]]) && b[36] > 0.5).length;
  say(!away, `he comes to rest with chest and head at ${b[22].toFixed(2)} and ${b[36].toFixed(2)} m${high < 0.5 ? ', on the floor' : ''}; what he lies on is missing in ${away} of 16 views`);
}

{
  const ask = await open([ME, { id: 'p01', at: [4.8, 0, 0.1], yaw: -1.57 }, { id: 'p02', at: [2.25, 0, 2.05], yaw: 3.14 }]), w = new Watch(0, 1 / 6000), away = lens(0, 1.2, 7, [-5, 0, -3]);
  let was = ask({ run: 0 }), m = was, jumps = 0, second = 0, first = 0;
  const look = () => { const r = w.look(m, was, away, null); was = m; return r; };
  for (let k = 0; k < 60 * 9; k++) {
    const b = m.frame.people[k < 60 ? 1 : 2].bones;
    m = ask({ run: 100 }, k === 30 || k === 90 ? [shot([b[21] - 0.8, b[22] - 0.2, b[23]], [1, 0, 0])] : []);
    const r = look();
    if (r.includes(1)) first++;
    if (r.includes(2)) second++; else if (second && k < 90 + 60 * 5) jumps++;
  }
  say(first > 55 && first < 65 && second > 340 && second < 370 && !jumps, `two men shot one second apart: the first is watched for ${(first / 60).toFixed(1)} s, then the second for ${(second / 60).toFixed(1)} s, with ${jumps} pictures between`);
  const at = (tick) => { for (;;) { m = ask({ look: tick, spacing: 100 }); if (Math.abs(m.tick - tick) <= 50) break; } return look(); };
  const hit = m.head - (60 * 9 - 91) * 100;
  say(at(hit - 3000).includes(2) && at(hit + 3000).includes(2) && !at(hit - 9000).includes(2), 'wound back he is watched from a second before the hit');
  m = ask({ run: 100 }, [[2, 0, -5, 1, -3, 0]]); look();
  for (let k = 0; k < 120; k++) m = ask({ run: 100 }), look();
  say(!look().includes(2), 'and no more in a story in which nobody shoots him');
}
{
  const [W, H, D] = room.size, R = [W / 2, H, D / 2], any = (a, b) => a + (b - a) * Math.random();
  const walls = [['west', 0, -1], ['east', 0, 1], ['north', 2, -1], ['south', 2, 1]];
  const inner = new Box3(new Vector3(1.55, 0, 1), new Vector3(1.65, H, D / 2)), column = new Box3(new Vector3(-1.4, 0, -1.1), new Vector3(-1, H, -0.7));
  let blocked = 0, stands = 0, jump = 0, hid = 0, n = 0;
  for (let k = 0; k < 200_000; k++) {
    const p = [any(-R[0], R[0]), any(0.2, 2), any(-R[2], R[2])], { from } = lens(any(-Math.PI, Math.PI), any(0.05, 1.3), Math.exp(any(Math.log(0.5), Math.log(9))), p), gone = wallsGone(from, room.size);
    for (const [w, i, side] of walls) {
      const out = side * from[i] - R[i];
      if (out > -0.05 && gone[w] < 1) blocked++;
      if (out < -0.5 - 0.2 * Math.hypot(...from) && gone[w] > 0) stands++;
    }
    const by = from.map((v, i) => v + (i === 1 ? 0 : any(-0.02, 0.02))), then = wallsGone(by, room.size);
    for (const [w, i, side] of walls) if (side * from[i] - R[i] > 0) jump = Math.max(jump, Math.abs(then[w] - gone[w]));
    // Lenses up to and inside the partition and the column, and somebody well behind them.
    for (const box of [inner, column]) {
      const mid = box.getCenter(new Vector3()), turn = any(-0.9, 0.9) + (k & 1 ? Math.PI : 0), far = Math.exp(any(Math.log(0.02), Math.log(20))), c = Math.cos(turn), z = Math.sin(turn);
      const on = [mid.x, any(0.3, 2), box === inner ? any(1.3, 3.4) : mid.z], eye = [on[0] - c * far, on[1], on[2] - z * far], who = [on[0] + c * 0.8, on[1], on[2] + z * 0.8];
      n++;
      if (between(eye, [who], box) < 1) hid++;
    }
  }
  say(!blocked && !stands && !jump, `200000 lenses: a wall that one is at or behind still stands for ${blocked}, wavers for one behind it by ${jump.toFixed(3)}, and is missing for ${stands} far inside`);
  say(!hid, `the partition and the column stand before ${hid} of ${n} people looked at from up to inside them`);
}
console.log(faults ? `${faults} faults` : 'no faults');
process.exit(faults ? 1 : 0);
