import materials from '../../../../spec/materials.json';
import roomJson from '../../../../spec/room.json';
import { SEGMENTS, type CameraState, type FrameInput, type OverlayItems, type PersonView, type RoomSpec, type ScarView, type WorldDefs } from '../frame';
import { bends, type PersonSpec } from '../people';
import poses from '../../../../assets/people/poses.json';
import { gunDefs } from './guns';
import type { Area } from '../../world/area';

const room = roomJson as unknown as RoomSpec;
const spawns = roomJson.spawns;
const hash = (n: number) => { const x = Math.sin(n * 127.1 + 11.7) * 43758.5453; return x - Math.floor(x); };

const specs = import.meta.glob<PersonSpec>('../../../../spec/people/*.json', { import: 'default', eager: true });
const rest = (id: string): number[][] => { const j = specs[`../../../../spec/people/${id}.json`]!.joints; return SEGMENTS.map((s) => [...j[s]]); };
const PARENT = [-1, 0, 1, 2, 3, 4, 3, 6, 7, 8, 3, 10, 11, 12, 0, 14, 15, 16, 0, 18, 19, 20];

type Q = [number, number, number, number];
const mul = (a: Q, b: Q): Q => [
  a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
  a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]];
const rot = (q: Q, v: number[]): [number, number, number] => {
  const [x, y, z, w] = q, [a, b, c] = v as [number, number, number];
  const tx = 2 * (y * c - z * b), ty = 2 * (z * a - x * c), tz = 2 * (x * b - y * a);
  return [a + w * tx + y * tz - z * ty, b + w * ty + z * tx - x * tz, c + w * tz + x * ty - y * tx];
};
const ax = (x: number, y: number, z: number, a: number): Q => { const s = Math.sin(a / 2); return [x * s, y * s, z * s, Math.cos(a / 2)]; };

function pose(pos: readonly number[], yaw: number, local: Record<number, Q>, rest: number[][], drop = 0, root: Q = [0, 0, 0, 1]): Float32Array {
  const out = new Float32Array(22 * 7), R: Q[] = [], P: [number, number, number][] = [];
  for (let i = 0; i < 22; i++) {
    const p = PARENT[i]!, l = local[i] ?? [0, 0, 0, 1];
    if (p < 0) { R[0] = mul(mul(ax(0, 1, 0, yaw), root), l); P[0] = [pos[0]!, pos[1]! + rest[0]![1] - drop, pos[2]!]; }
    else {
      R[i] = mul(R[p]!, l);
      const d = rot(R[p]!, [rest[i]![0] - rest[p]![0], rest[i]![1] - rest[p]![1], rest[i]![2] - rest[p]![2]]);
      P[i] = [P[p]![0] + d[0], P[p]![1] + d[1], P[p]![2] + d[2]];
    }
    out.set([...P[i]!, ...R[i]!], i * 7);
  }
  return out;
}

/** `cast=p01` in the page address fills every part with one person. */
/** `cast=p01,p02` in the page's address names who is there, `crowd=10` how many; past the fourth they lie on the floor. */
const PAGE = new URLSearchParams(location.search);
const CAST = Array.from({ length: Number(PAGE.get('crowd') ?? 4) }, (_, i) => { const c = (PAGE.get('cast') ?? 'p01,p02,p03,p04').split(','); return c[i % c.length]!; });
export const world: WorldDefs = {
  materials, room,
  bodyMeshes: room.props.map((p) => p.mesh),
  people: CAST,
  guns: gunDefs,
  shardDefs: Array.from({ length: 260 }, (_, i) => {
    // A broken plate: an irregular outline, extruded.
    const glass = i < 200, r = glass ? 0.006 + 0.005 * hash(i) : 0.01 + 0.03 * hash(i), t = glass ? 0.005 : 0.0062, n = 4 + (i % 3), p: number[] = [], nor: number[] = [], layer: number[] = [], index: number[] = [];
    const ring = Array.from({ length: n }, (_, k) => { const a = ((k + 0.7 * hash(i * 7 + k)) / n) * 6.283, q = r * (0.7 + 0.5 * hash(i * 3 + k)); return [Math.cos(a) * q, Math.sin(a) * q] as const; });
    for (const s of [1, -1]) { const b = p.length / 3; ring.forEach(([x, y]) => { p.push(x, y, s * t); nor.push(0, 0, s); layer.push(0); }); for (let k = 1; k + 1 < n; k++) index.push(b, s > 0 ? b + k : b + k + 1, s > 0 ? b + k + 1 : b + k); }
    ring.forEach(([x, y], k) => { const [u, v] = ring[(k + 1) % n]!, b = p.length / 3, l = Math.hypot(u - x, v - y); p.push(x, y, t, x, y, -t, u, v, -t, u, v, t); for (let q = 0; q < 4; q++) { nor.push((v - y) / l, -(u - x) / l, 0); layer.push(glass ? 8 : 1); } index.push(b, b + 1, b + 2, b, b + 2, b + 3); });
    return { material: glass ? 9 : 3, positions: new Float32Array(p), normals: new Float32Array(nor), layer, index: new Uint32Array(index) };
  }),
};

/** Opens places beside the shop: `world=street` in the page's address. The people then stand out there. */
export function openMock(areas: readonly Area[]): void {
  Object.assign(world, { areas, bodyMeshes: [room, ...areas].flatMap((r) => r.props.map((p) => p.mesh)) });
}
const outThere = () => (scene.has('indoors') ? undefined : world.areas?.findLast((a) => a.spawns)?.spawns);

export const scene = new Set<string>();
/** Puts one person from `assets/people/poses.json` in a chosen spot: `pose=slump&at=-3.4,1.2,-90` (x, z, yaw in degrees), `face=` in place of the pose's own look. */
export const model: { pose: string | null; at: [number, number, number]; face: number[] | null } = { pose: null, at: [4.8, 0.1, -90], face: null };
function posed(person: string): PersonView {
  const p = (poses as Record<string, Record<string, { bones: number[]; fingers: number[]; face: number[] }>>)[model.pose!]![person]!;
  const [x, z, deg] = model.at, turn = ax(0, 1, 0, (deg * Math.PI) / 180), bones = new Float32Array(p.bones);
  for (let o = 0; o < bones.length; o += 7) {
    const v = rot(turn, [...bones.slice(o, o + 3)]), q = mul(turn, [...bones.slice(o + 3, o + 7)] as Q);
    bones.set([v[0] + x, v[1], v[2] + z, ...q], o);
  }
  return { bones, fingers: bends(p.fingers), face: new Float32Array(model.face ?? p.face) };
}
/** Real scars and glass from `tools/damage`, when the page has loaded them. */
export const fixture: { scars: ScarView[]; glass: Float32Array; gun: { index: number; view: Float32Array; rounds: number[] } | null } = { scars: [], glass: new Float32Array(0), gun: null };

/** A made-up but steady world: the room at rest, people swaying, a shot now and then. */
export function mockFrame(time: number, dt: number): FrameInput {
  const props = [room, ...(world.areas ?? [])].flatMap((r) => r.props), bodies = new Float32Array(props.length * 8), street = outThere();
  props.forEach((p, i) => bodies.set([i, ...p.pos, ...p.quat], i * 8));
  const people: PersonView[] = [];
  const add = (bones: Float32Array, curl = 0.35, face: number[] = [0.12, 0, 0, 0, 0, 0]) => people.push({ bones, fingers: bends(new Array<number>(10).fill(curl)), face: new Float32Array(face) });
  const sway = Math.sin(time * 1.3) * 0.012, down = ax(0, 0, 1, -0.62), downR = ax(0, 0, 1, 0.62);
  // Aiming: both arms swung forward and in from the rest pose.
  const me = street?.shooter ?? spawns.shooter;
  add(pose(me.pos, me.yaw, { 1: ax(1, 0, 0, 0.05), 7: mul(ax(0, 1, 0, -1.25), ax(0, 0, 1, 0.72)), 8: ax(0, 1, 0, -0.35), 11: mul(ax(0, 1, 0, 1.25), ax(0, 0, 1, -0.72)), 12: ax(0, 1, 0, 0.35) }, rest(CAST[0]!)), 0.8);
  const you = street?.people[0] ?? spawns.people[0]!;
  add(pose(you.pos, you.yaw, { 1: ax(1, 0, 0, 0.03 + sway), 7: down, 11: downR }, rest(CAST[1]!)));
  add(pose([2.9, 0, -0.4], 1.9, { 0: ax(1, 0, 0, 0.1), 7: down, 11: downR, 14: ax(1, 0, 0, -0.25), 18: ax(1, 0, 0, 0.2) }, rest(CAST[2]!)));
  if (scene.has('run')) people[1] = { ...people[1]!, bones: pose([4.8 - (time % 3) * 1.6, 0, 0.1], -Math.PI / 2, { 7: ax(1, 0, 0, Math.sin(time * 9)), 11: ax(1, 0, 0, -Math.sin(time * 9)), 14: ax(1, 0, 0, -Math.sin(time * 9) * 0.6), 18: ax(1, 0, 0, Math.sin(time * 9) * 0.6) }, rest(CAST[1]!)) };
  // Lying on his back.
  add(pose([0.4, 0, 0.2], 0.7, { 7: down, 14: ax(0, 0, 1, 0.15), 15: ax(1, 0, 0, 0.5) }, rest(CAST[3]!), 0.86, ax(1, 0, 0, -Math.PI / 2)));
  for (let i = 4; i < CAST.length; i++) add(pose([-3.4 + (i - 4) * 1.35, 0, 1.3 + hash(i) * 1.2], hash(i + 20) * 6.28, { 7: ax(0, 0, 1, -0.2 - hash(i + 30) * 0.5), 11: ax(0, 0, 1, 0.1 + hash(i + 40) * 0.6), 14: ax(0, 0, 1, 0.2 * hash(i + 50)), 15: ax(1, 0, 0, 0.9 * hash(i + 60)) }, rest(CAST[i]!), 0.86, ax(1, 0, 0, -Math.PI / 2)));

  if (street) for (let i = 2; i < people.length; i++) { const s = street.people[(i - 1) % street.people.length]!; people[i] = { ...people[i]!, bones: pose(s.pos, s.yaw, { 7: down, 11: downR, 14: ax(1, 0, 0, -0.2), 18: ax(1, 0, 0, 0.15) }, rest(CAST[i]!)) }; }
  if (model.pose) people.forEach((_, i) => { people[i] = i === 1 ? posed(CAST[1]!) : { ...people[i]!, bones: pose([0, -40, 0], 0, {}, rest(CAST[i]!)) }; });

  const rounds: number[] = [];
  for (let i = 0; i < (scene.has('empty') ? 0 : 40); i++) {
    const a = hash(i) * 6.283;
    rounds.push(1, -4.3 + hash(i + 50) * 1.6, 0.005, 0.5 + hash(i + 90) * 1.8, 0, Math.sin(a / 2), 0, Math.cos(a / 2), i > 37 ? 0.8 : 0);
  }
  const muzzle = scene.has('near') ? [1.1, 1.28 + hash(4) * 0.1, 2.09] : [-4.02, 1.43, 0.1], T0 = 2, light: number[] = [], grains: number[] = [], marks: number[] = [], clouds: number[] = [], glow: number[] = [];
  const pulse = (t: number) => (t < 0 ? 0 : 1 - Math.exp(-((t / 0.0009) ** 1.5)));
  const joules = 14 * (pulse(time - T0) - pulse(time - dt - T0));
  if (joules > 1e-6) { light.push(...muzzle, 1, 0.01, 0, joules, 2400, 0.03); glow.push(muzzle[0]! + 0.1, muzzle[1]!, muzzle[2]!, 2e-3, 3e-4, 3e-4, 0, 0, 0, joules, 2400); }
  if (scene.has('heap')) for (let i = 0; i < 500; i++) {
    const a = hash(i + 900) * 6.283, d = 0.9 * Math.sqrt(hash(i + 1500));
    rounds.push(1, -2.6 + d * Math.cos(a * 7), 0.005, 0.8 + d * Math.sin(a * 7), 0, Math.sin(a / 2), 0, Math.cos(a / 2), i % 40 ? 0 : 0.5);
  }
  if (scene.has('dust') && !fixture.gun) for (let i = 0; i < 90; i++) {
    const smoke = i % 3 === 0, s = 0.02 + 0.05 * hash(i + 700);
    const at = smoke ? [-3.7 + hash(i + 1) * 0.7, 1.45 + hash(i + 2) * 0.25, 0.1 + (hash(i + 3) - 0.5) * 0.25] : [1.45 - hash(i + 4) * 0.5, 1.3 + (hash(i + 5) - 0.7) * 0.7, 2.0 + (hash(i + 6) - 0.5) * 0.5];
    clouds.push(...at, s * s, s * s * 0.4, s * s * 0.7, 0, 0, 0, 5e-4 * hash(i + 8), smoke ? -1 : i % 3 === 1 ? 3 : 4);
  }
  if (scene.has('marks')) {
    const mark = (kind: number, p: number[], n: number[], t: number[], size: number, depth: number, i: number) => marks.push(kind, -1, ...p, ...n, ...t, size, depth, hash(i));
    const drop = (p: number[], ml: number, film: number, i: number, n = [0, 1, 0]) => mark(6, p, n, n[1] ? [1, 0, 0] : [0, 1, 0], Math.sqrt(ml * 1e-6 / (Math.PI * film)), film, i);
    for (let i = 0; i < 26; i++) { const a = hash(i + 30) * 6.283, r = 0.16 * Math.sqrt(hash(i + 60)); drop([-0.7 + Math.cos(a) * r, 0, 1.15 + Math.sin(a) * r], 3 + 12 * hash(i + 90), 0.0005 + 0.0014 * hash(i + 120), i); }
    for (let i = 0; i < 90; i++) { const a = hash(i + 230) * 6.283, r = 0.1 + 0.9 * hash(i + 260) ** 2; drop([-0.5 + Math.cos(a) * r * 1.4, 0, 1.1 + Math.sin(a) * r], 0.005 + 0.08 * hash(i + 290) ** 4, 0.00045, i + 200); }
    for (let i = 0; i < 60; i++) { const a = hash(i + 430) * 6.283, r = 0.35 * hash(i + 460); drop([1.54, 1.2 + Math.sin(a) * r, 2.2 + Math.cos(a) * r], 0.003 + 0.1 * hash(i + 490) ** 5, 0.00045, i + 400, [-1, 0, 0]); }
    for (let i = 0; i < 14; i++) mark(7, [0.0 + i * 0.035, 0, 1.0 + 0.012 * i + 0.02 * hash(i)], [0, 1, 0], [0.9, 0, 0.436], 0.03 + 0.012 * hash(i + 5), 3e-5 + 1e-4 * hash(i + 9) * (1 - i / 14), i + 600);
  }
  const shards: number[] = [], bullets: number[] = [];
  if (scene.has('shards')) for (let i = 0; i < 260; i++) {
    const g = i < 200, a = hash(i + 400) * 6.283, b = 0.25 * hash(i + 401);
    shards.push(i, (g ? -2.9 : 1.2) + (hash(i + 402) - 0.5) * 0.8, g ? 0.006 : 0.008, (g ? 1.35 : 0.75) + (hash(i + 403) - 0.5) * 0.9, Math.sin(a / 2) * Math.SQRT1_2, Math.sin(b), Math.cos(a / 2) * Math.SQRT1_2, Math.SQRT1_2);
  }
  if (scene.has('bullet')) bullets.push(-3.75, 1.43, 0.1, 360, 0, 0, 0.009, 0);
  const held = fixture.gun, away = (i: number) => new Float32Array((1 + gunDefs[i]!.parts.length) * 7).fill(-50);
  if (held) rounds.push(...held.rounds);
  const panes = new Float32Array([room, ...(world.areas ?? [])].reduce((n, r) => n + r.panes.length, 0) * 8);
  if (scene.has('ruin')) panes.set([2], (room.panes.length - 1) * 8);
  if (scene.has('craze')) { panes.set([1, 0.23, 0.285, 9, 0.01], (room.panes.length - 1) * 8); panes.set([1, 0.1, 0.2, 0.61, 0.01], 0); }
  return {
    time, dt, world, bodies, people: held ? [] : scene.has('empty') ? people.map(gone) : people, guns: held ? gunDefs.map((_, i) => (i === held.index ? held.view : away(i))) : [], rounds: new Float32Array(rounds), bullets: new Float32Array(bullets), shards: scene.has('ruin') ? fixture.glass : new Float32Array(shards),
    marks: new Float32Array(marks), grains: new Float32Array(grains), light: new Float32Array(light), clouds: new Float32Array(clouds), glow: new Float32Array(glow), events: new Float32Array(0), air: null,
    panes, scars: fixture.scars,
  };
}

/** A person out of sight, for pictures of the bare room. */
const gone = (p: PersonView): PersonView => ({ ...p, bones: p.bones.map((v, i) => (i % 7 === 1 ? v - 50 : v)) });

const orbit = (target: [number, number, number], az: number, el: number, dist: number, fovDeg: number, fStop = 0): CameraState => {
  const a = (az * Math.PI) / 180, e = (el * Math.PI) / 180;
  return { target, position: [target[0] + dist * Math.cos(e) * Math.sin(a), target[1] + dist * Math.sin(e), target[2] + dist * Math.cos(e) * Math.cos(a)], fovY: (fovDeg * Math.PI) / 180, fStop };
};
const at = (position: [number, number, number], target: [number, number, number], fovDeg: number): CameraState => ({ position, target, fovY: (fovDeg * Math.PI) / 180, fStop: 0 });
const ref = (sx: number, sz: number): CameraState => {
  const e = (35 * Math.PI) / 180, a = (42 * Math.PI) / 180, d = 25.5;
  return at([d * sx * Math.cos(e) * Math.cos(a), 0.75 + d * Math.sin(e), d * sz * Math.cos(e) * Math.sin(a)], [0, 0.75, 0], 20);
};
/** `cam=tx,ty,tz,az,el,dist,fov` about the posed person: target in their frame, azimuth 0 in front of them and 90 on their left. */
export function near(spec: string): CameraState {
  const [tx = 0, ty = 1, tz = 0, az = 0, el = 0, dist = 3, fov = 20] = spec.split(',').map(Number), [x, z, deg] = model.at;
  const t = rot(ax(0, 1, 0, (deg * Math.PI) / 180), [tx, ty, tz]);
  return orbit([t[0] + x, t[1], t[2] + z], az + deg, el, dist, fov);
}
export const views: Record<string, CameraState> = {
  // The room art's own path-traced reference cameras (assets/room/scene.py).
  r_bench: at([3.2, 2.0, 0.15], [4.75, 0.92, 1.38], 24),
  r_studs: at([3.6, 2.0, -0.6], [1.6, 1.25, 1.65], 32),
  r_tiling: at([3.3, 2.0, -1.0], [2.0, 1.15, -3.72], 30),
  r_brick: at([-0.6, 1.9, -0.6], [-2.4, 1.1, -3.7], 34),
  r_column: at([-3.0, 1.0, 0.6], [-1.2, 0.35, -0.9], 22),
  r_east: at([2.4, 1.5, 0.1], [6, 0.8, 0.35], 40),
  r_stair: at([1.3, 2.1, -0.2], [4.2, 0.8, -2.9], 34),
  r_door: at([3.9, 2.4, -1.2], [6.0, 1.95, -2.95], 34),
  r_windows: at([-1.2, 2.0, 1.1], [-6.0, 1.3, 1.2], 48),
  r_floor: at([-1.2, 1.7, 1.9], [0.4, 0, 0.5], 30),
  r_sw: ref(-1, 1), r_se: ref(1, 1), r_nw: ref(-1, -1), r_ne: ref(1, -1),
  wide: orbit([0, 0.9, 0], 28, 32, 26, 20),
  east: orbit([3.5, 0.9, 0], -52, 26, 20, 14),
  west: orbit([-2, 0.9, 0], 125, 28, 22, 17),
  man: orbit([4.8, 1.0, 0.1], -35, 16, 12, 11),
  bench: orbit([4.9, 0.85, 1.4], -30, 34, 8, 11),
  flash: orbit([-3.4, 1.4, 0.1], 20, 14, 9, 14),
  plume: orbit([-3.92, 1.43, 0.1], 15, 10, 4, 6),
  body: orbit([0.4, 0.1, 0.5], 40, 35, 9, 14),
  face: orbit([4.72, 1.6, 0.1], -70, 6, 5, 5.5),
  portrait: orbit([4.70, 1.60, 0.1], -75, 2, 1.6, 14), eyes: orbit([4.68, 1.70, 0.1], -80, 2, 1.0, 6), hands: orbit([4.7, 0.85, 0.1], -70, 10, 2.2, 18), boots: orbit([4.75, 0.12, 0.1], -60, 14, 2.4, 16),
  hole: orbit([1.55, 1.3, 2.1], -70, 12, 4, 9),
  exit: orbit([1.56, 1.43, 1.65], 110, 10, 2.4, 9),
  entry: orbit([1.54, 1.43, 1.65], -70, 10, 2.4, 9),
  crater: orbit([-1.4, 1.2, -0.9], -70, 12, 2.4, 7),
  plasterhit: orbit([6, 1.25, 1.0], -70, 12, 2.4, 7),
  brickhit: orbit([-2.5, 1.31, -3.76], 20, 12, 2.4, 7),
  tilehit: orbit([1.2, 0.87, -3.74], 20, 12, 2.4, 7),
  woodhit: orbit([1.648, 1.2, 1.423], 70, 12, 2.4, 7),
  steelhit: orbit([6, 1.66, -3.0], -70, 12, 2.4, 9),
  floorhit: orbit([3.0, 0, 0.6], -20, 30, 2.4, 7),
  floor: orbit([0, 0, 0.9], 10, 38, 6, 12),
  through: at([2.0, 1.7, 3.3], [6, 1.2, 1.9], 44),
  heap: orbit([-2.6, 0, 0.8], 160, 34, 3, 26),
  glass: orbit([-3, 1.4, 2.4], 60, 16, 9, 16),
  ruin: orbit([-3, 1.0, 2.6], 60, 14, 9, 17),
  dice: orbit([-2.8, 0.02, 2.4], 60, 30, 3, 9),
  crack: orbit([-3, 1.45, 2.6], 70, 10, 3, 10),
  shards: orbit([-2.9, 0, 1.35], 30, 32, 6, 9),
  bullet: orbit([-3.8, 1.43, 0.1], 15, 10, 4, 4),
  cases: orbit([-3.7, 0.02, 1.2], -40, 26, 3, 9, 4),
  tile: orbit([1.7, 1.1, -3.7], 25, 22, 9, 16),
  door: orbit([5.4, 1.8, -2.9], -60, 14, 9, 14),
  run: orbit([3.6, 1.0, 0.1], -10, 18, 13, 13, 4),
  port: orbit([-3.7, 0.1, 1.2], -40, 30, 3, 8),
};

/** A camera written out in the address, metres and degrees: `@eye@target@fov`, each point as x_y_z. */
export function placed(name: string): CameraState | null {
  if (!name.startsWith('@')) return null;
  const [eye, to, fov] = name.slice(1).split('@').map((p) => p.split('_').map(Number)) as [number[], number[], number[]];
  return at(eye as [number, number, number], to as [number, number, number], fov[0]!);
}

/** Everything the physics overlay can show, for the shooter. */
export function mockOverlay(f: FrameInput): OverlayItems {
  const at = (p: number, s: number) => Array.from(f.people[p]!.bones.slice(s * 7, s * 7 + 3));
  const [x, y, z] = at(1, 1) as [number, number, number];
  const support = new Float32Array([4.95, 0.004, -0.1, 4.95, 0.004, 0.3, 4.65, 0.004, 0.34, 4.6, 0.004, -0.14]);
  return {
    points: new Float32Array([x, y, z, 6, 1, x, 0.005, z, 4, 1]),
    lines: new Float32Array([x, y, z, x, 0.005, z, 1, -4.02, 1.43, 0.1, 4.72, 1.38, 0.12, 3]),
    arrows: new Float32Array([4.8, 0.01, -0.03, 0.02, 0.42, 0, 2, 4.8, 0.01, 0.22, -0.02, 0.38, 0.01, 2]),
    arcs: new Float32Array([14, 15, 16, 18, 19, 20, 7, 11].flatMap((s, i) => [...at(1, s), 0, 0, (i % 2 ? -1 : 1) * (1 + 0.5 * i), 0.07, 5])),
    polygons: [{ points: support, color: 4 }],
  };
}
