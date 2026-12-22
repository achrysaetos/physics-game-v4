import materials from '../../../../spec/materials.json';
import roomJson from '../../../../spec/room.json';
import type { CameraState, FrameInput, PersonView, RoomSpec, WorldDefs } from '../frame';

const room = roomJson as unknown as RoomSpec;
const spawns = roomJson.spawns;
const hash = (n: number) => { const x = Math.sin(n * 127.1 + 11.7) * 43758.5453; return x - Math.floor(x); };

/** Rest-pose joint centres of a 1.78 m stand-in, until the people agent's specs arrive. */
const REST: [number, number, number][] = [
  [0, 0.95, 0], [0, 1.05, 0], [0, 1.18, 0], [0, 1.32, 0], [0, 1.5, 0], [0, 1.58, 0],
  [0.03, 1.45, 0], [0.18, 1.45, 0], [0.38, 1.25, 0], [0.56, 1.07, 0],
  [-0.03, 1.45, 0], [-0.18, 1.45, 0], [-0.38, 1.25, 0], [-0.56, 1.07, 0],
  [0.09, 0.92, 0], [0.09, 0.5, 0], [0.09, 0.08, 0], [0.09, 0.03, 0.13],
  [-0.09, 0.92, 0], [-0.09, 0.5, 0], [-0.09, 0.08, 0], [-0.09, 0.03, 0.13],
];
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

function pose(pos: readonly number[], yaw: number, local: Record<number, Q>, drop = 0, root: Q = [0, 0, 0, 1], rest = REST): Float32Array {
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

export const world: WorldDefs = {
  materials, room,
  bodyMeshes: room.props.map((p) => p.mesh),
  people: ['p01', 'p02', 'p03'],
  guns: [{ id: 'pistol', parts: [] }],
  shardDefs: [],
};

/** A made-up but steady world: the room at rest, people swaying, a shot now and then. */
export function mockFrame(time: number, dt: number): FrameInput {
  const bodies = new Float32Array(room.props.length * 8);
  room.props.forEach((p, i) => bodies.set([i, ...p.pos, ...p.quat], i * 8));
  const down = ax(0, 0, 1, -0.75), downR = ax(0, 0, 1, 0.75);
  const people: PersonView[] = [];
  const add = (bones: Float32Array) => people.push({ bones, fingers: new Float32Array(10).fill(0.35), face: new Float32Array(6) });
  const sway = Math.sin(time * 1.3) * 0.012;
  add(pose(spawns.shooter.pos, spawns.shooter.yaw, { 1: ax(1, 0, 0, 0.05), 7: mul(ax(1, 0, 0, -1.35), ax(0, 1, 0, -0.5)), 8: ax(0, 1, 0, -0.5), 11: mul(ax(1, 0, 0, -1.35), ax(0, 1, 0, 0.5)), 12: ax(0, 1, 0, 0.5) }));
  add(pose(spawns.people[0]!.pos, spawns.people[0]!.yaw, { 1: ax(1, 0, 0, 0.03 + sway), 7: down, 11: downR }));
  add(pose([2.9, 0, -0.4], 1.9, { 0: ax(1, 0, 0, 0.1), 7: down, 11: downR, 14: ax(1, 0, 0, -0.25), 18: ax(1, 0, 0, 0.2) }));

  const rounds: number[] = [];
  for (let i = 0; i < 40; i++) {
    const a = hash(i) * 6.283;
    rounds.push(1, -4.3 + hash(i + 50) * 1.6, 0.005, 0.5 + hash(i + 90) * 1.8, 0, Math.sin(a / 2), 0, Math.cos(a / 2), i > 37 ? 0.8 : 0);
  }
  return {
    time, dt, world, bodies, people, guns: [], rounds: new Float32Array(rounds), bullets: new Float32Array(0), shards: new Float32Array(0),
    marks: new Float32Array(0), grains: new Float32Array(0), light: new Float32Array(0), events: new Float32Array(0), air: null,
    panes: new Float32Array(room.panes.length * 8),
  };
}

const orbit = (target: [number, number, number], az: number, el: number, dist: number, fovDeg: number, fStop = 0): CameraState => {
  const a = (az * Math.PI) / 180, e = (el * Math.PI) / 180;
  return { target, position: [target[0] + dist * Math.cos(e) * Math.sin(a), target[1] + dist * Math.sin(e), target[2] + dist * Math.cos(e) * Math.cos(a)], fovY: (fovDeg * Math.PI) / 180, fStop };
};
export const views: Record<string, CameraState> = {
  wide: orbit([0, 0.9, 0], 28, 32, 26, 20),
  east: orbit([3.5, 0.9, 0], -52, 26, 20, 14),
  west: orbit([-2, 0.9, 0], 125, 28, 22, 17),
  man: orbit([4.8, 1.0, 0.1], -35, 16, 12, 11),
  bench: orbit([4.9, 0.85, 1.4], -30, 34, 8, 11),
  port: orbit([-3.7, 0.1, 1.2], -40, 30, 3, 8),
};
