import * as THREE from 'three';
import { u, type Uniforms } from './gl';
import { STRIDE, type FrameInput, type PropShape, type Vec3, type WorldDefs } from './frame';

/** A person as balls: halfway between the joints of these two segments, and how much of him that is. */
const LIMBS: readonly (readonly [number, number, number])[] = [
  [0, 0, 2], [0, 3, 2], [3, 3, 3], [5, 5, 3], [7, 8, 1], [8, 9, 1], [9, 9, 1], [11, 12, 1], [12, 13, 1], [13, 13, 1], [14, 15, 1], [15, 16, 1], [16, 17, 1], [18, 19, 1], [19, 20, 1], [20, 21, 1],
];
const WHOLE = LIMBS.reduce((n, l) => n + l[2], 0);
/** Things lighter and smaller than this, kg and m, hide nobody. */
const HEAVY = 5, WIDE = 0.5;
/** They go once this much of a person is behind them, one that hides less than OWN stays, and they come back after CALM seconds with less than SEEN. */
const HIDDEN = 0.3, OWN = 0.08, SEEN = 0.12, CALM = 0.8;
/** What has gone or come stays so for a while, s, however people fall about. */
const SETTLED = 1;
/** Somebody lies on it when a chest or a head is this far above its foot, m, for so long, s of the game's time. */
const OFF_FLOOR = 0.3, LAIN = 0.3;
/** What is left standing of them, m, how far above them things may lie that go with them, and how much one may sink into another it stands on. */
const STUMP = 0.06, ON_TOP = 0.3, TOUCH = 0.04;
/** How many can be gone at once, as in globals.glsl. */
const GONE = 8;

/** Where the limbs of the people who are watched are. */
export function limbs(watch: readonly number[], { people }: FrameInput): Vec3[] {
  return watch.flatMap((who) => {
    const b = people[who]?.bones;
    return b ? LIMBS.map(([i, j]): Vec3 => [(b[i * 7]! + b[j * 7]!) / 2, (b[i * 7 + 1]! + b[j * 7 + 1]!) / 2, (b[i * 7 + 2]! + b[j * 7 + 2]!) / 2]) : [];
  });
}

/** A big loose thing: its solid parts in its own axes, and how it stood in the last picture. */
class Thing {
  /** 0 stands, 1 is gone; where the cut ends below and above. */
  now = 0; base = 0; top = 0;
  goes = false;
  /** For how long, s: since it last went or came, with nobody behind it, with somebody on it. */
  since = Infinity; calm = 0; lain = 0;
  readonly turned = new THREE.Quaternion();
  readonly box = new THREE.Box3();
  /** Its outline on the floor: the middle, which way it runs, half its length and width. */
  readonly at = new THREE.Vector4();
  readonly half = new THREE.Vector2();
  private readonly pose = new Float32Array(7).fill(NaN);

  constructor(readonly o: number, readonly parts: THREE.Box3[]) {}

  /** True when it has moved. */
  place(bodies: Float32Array): boolean {
    const p = bodies.subarray(this.o + 1, this.o + 8);
    if (this.pose.every((v, i) => Math.abs(v - p[i]!) < 1e-4)) return false;
    this.pose.set(p);
    const q = new THREE.Quaternion(p[3], p[4], p[5], p[6]), corners = this.parts.flatMap(({ min, max }) => Array.from({ length: 8 }, (_, i) => new THREE.Vector3(i & 1 ? max.x : min.x, i & 2 ? max.y : min.y, i & 4 ? max.z : min.z)));
    const size = this.parts.reduce((all, b) => all.union(b), new THREE.Box3()).getSize(new THREE.Vector3());
    this.turned.copy(q).conjugate();
    const along = [new THREE.Vector3(size.x, 0, 0), new THREE.Vector3(0, size.y, 0), new THREE.Vector3(0, 0, size.z)].map((v) => v.applyQuaternion(q)).reduce((a, b) => (Math.hypot(b.x, b.z) > Math.hypot(a.x, a.z) ? b : a));
    const n = Math.hypot(along.x, along.z), c = along.x / n, s = along.z / n, flat = new THREE.Box2();
    this.box.makeEmpty();
    for (const v of corners) {
      v.applyQuaternion(q);
      flat.expandByPoint(new THREE.Vector2(c * v.x + s * v.z, c * v.z - s * v.x));
      this.box.expandByPoint(v.add(new THREE.Vector3(p[0], p[1], p[2])));
    }
    const m = flat.getCenter(new THREE.Vector2());
    this.at.set(p[0]! + c * m.x - s * m.y, p[2]! + s * m.x + c * m.y, c, s);
    flat.getSize(this.half).multiplyScalar(0.5).addScalar(0.02);
    return true;
  }

  over([x, , z]: Vec3): boolean {
    const { x: cx, y: cz, z: c, w: s } = this.at, dx = x - cx, dz = z - cz;
    return Math.abs(c * dx + s * dz) < this.half.x && Math.abs(c * dz - s * dx) < this.half.y;
  }

  /** Whether the line of sight goes through it well before it ends. */
  hides(eye: THREE.Vector3, p: Vec3): boolean {
    if (!crosses(A.copy(eye), B.set(...p), this.box)) return false;
    const [x, y, z] = this.pose, into = (v: THREE.Vector3) => v.set(v.x - x!, v.y - y!, v.z - z!).applyQuaternion(this.turned);
    const a = into(A), b = into(B);
    return this.parts.some((part) => crosses(a, b, part));
  }
}
const A = new THREE.Vector3(), B = new THREE.Vector3();

/**
 * Loose things as big as a bench, cut down to a stump with all that lies on them while they stand between the lens and somebody who is watched. What
 * stands on each other goes and comes together. Nothing goes from under a person or from under the player's hand. Only the eye misses them: their
 * shadows stay.
 */
export class Aside {
  private readonly at = Array.from({ length: GONE }, () => new THREE.Vector4());
  private readonly size = Array.from({ length: GONE }, () => new THREE.Vector4());
  private readonly n = u(0);
  private readonly held = u(-1);
  readonly uniforms: Uniforms = { uGoneAt: u(this.at), uGoneSize: u(this.size), uGoneN: this.n, uInHand: this.held };
  /** Per mesh, its solid parts in its own axes. */
  private shapes: (THREE.Box3[] | null)[] = [];
  private things: Thing[] = [];
  private stacks: Thing[][] = [];
  private known = 0;

  setWorld(world: WorldDefs): void {
    const props = new Map([world.room, ...(world.areas ?? [])].flatMap((r) => r.props.map((p) => [p.mesh, p] as const)));
    this.forget();
    this.shapes = world.bodyMeshes.map((name) => {
      const p = props.get(name), boxes = p && p.mass >= HEAVY ? (p.shapes ?? []).map(around) : [], size = boxes.reduce((all, b) => all.union(b), new THREE.Box3()).getSize(new THREE.Vector3());
      return Math.max(size.x, size.y, size.z) < WIDE || !boxes.length ? null : boxes;
    });
  }

  /** Everything stands again. */
  forget(): void { this.things = []; this.stacks = []; this.known = 0; this.n.value = 0; }

  /** `hold` is the place in `bodies` of what the player has in hand. Without `dt` things go at once. True while one is still on its way. */
  update(eye: THREE.Vector3, watch: readonly number[], frame: FrameInput, hold = -1, dt = Infinity): boolean {
    const { bodies } = frame, soon = 1 - Math.exp(-9 * dt);
    let moved = false;
    for (; this.known < bodies.length; this.known += STRIDE.bodies) {
      const parts = this.shapes[bodies[this.known]!];
      if (parts) this.things.push(new Thing(this.known, parts));
    }
    for (const t of this.things) if (t.o < bodies.length && t.place(bodies)) moved = true;
    if (moved) this.stacks = stacked(this.things);

    const seen = watch.map((w) => limbs([w], frame)), all = limbs(frame.people.map((_, i) => i), frame), h = hold * STRIDE.bodies, hand: Vec3 | null = hold < 0 ? null : [bodies[h + 1]!, bodies[h + 2]!, bodies[h + 3]!];
    const hidden = this.stacks.map((s) => seen.map((ls) => ls.flatMap((p, k) => (s.some((t) => t.hides(eye, p)) ? [k] : []))));
    const total = seen.map((_, w) => part(hidden.flatMap((of) => of[w]!)));
    this.stacks.forEach((s, i) => {
      const own = hidden[i]!.map(part), was = s.some((t) => t.goes), least = Math.min(...s.map((t) => t.since));
      const base = Math.min(...s.map((t) => t.box.min.y)), top = Math.max(...s.map((t) => t.box.max.y));
      const bars = own.some((n, w) => n >= OWN && total[w]! > HIDDEN), clear = own.every((n, w) => !n || total[w]! < SEEN);
      const under = hand !== null && s.some((t) => t.o === h || t.over(hand) && hand[1] > t.box.min.y && hand[1] < top + 2 * ON_TOP);
      const lies = (was || bars) && all.some((p, k) => LIMBS[k % LIMBS.length]![2] === 3 && p[1] > base + OFF_FLOOR && s.some((t) => p[1] > t.box.min.y && p[1] < t.box.max.y + ON_TOP && t.over(p)));
      const calm = clear ? Math.min(...s.map((t) => t.calm)) + dt : 0, lain = lies ? Math.max(...s.map((t) => t.lain)) + Math.abs(frame.dt) : 0;
      const goes = under || lain > LAIN ? false : least < SETTLED ? was : bars || was && calm < CALM;
      for (const t of s) {
        t.since = goes === t.goes ? t.since + dt : 0;
        if (!t.now) { t.base = base; t.top = top; } else { t.base += (base - t.base) * soon; t.top += (top - t.top) * soon; }
        Object.assign(t, { goes, calm, lain });
      }
    });

    let moves = false, n = 0;
    for (const t of this.things) {
      const d = +t.goes - t.now, now = Math.abs(d) < 2e-3 ? +t.goes : t.now + d * soon;
      moves ||= now !== t.now;
      t.now = now;
      if (!now || n === GONE) continue;
      this.at[n]!.copy(t.at);
      this.size[n++]!.set(t.half.x, t.half.y, THREE.MathUtils.lerp(t.top + ON_TOP, t.base + STUMP, now), t.top + ON_TOP);
    }
    this.n.value = n;
    this.held.value = hold;
    return moves;
  }

  /** Everything stands, for pictures that are not the player's. */
  whole(): void { this.n.value = 0; }
}

/** How much of a person these limbs are. */
const part = (ks: number[]): number => [...new Set(ks)].reduce((n, k) => n + LIMBS[k]![2], 0) / WHOLE;

/** Things that stand on each other, together. */
function stacked(things: readonly Thing[]): Thing[][] {
  const of = new Map(things.map((t) => [t, [t]]));
  for (const a of things) for (const b of things) {
    if (a === b || Math.abs(b.box.min.y - a.box.max.y) > TOUCH || a.box.min.x > b.box.max.x || a.box.max.x < b.box.min.x || a.box.min.z > b.box.max.z || a.box.max.z < b.box.min.z) continue;
    const s = of.get(a)!, r = of.get(b)!;
    if (s !== r) { s.push(...r); for (const t of r) of.set(t, s); }
  }
  return [...new Set(of.values())];
}

const ONE = new THREE.Vector3(1, 1, 1);

function around(s: PropShape): THREE.Box3 {
  const box = new THREE.Box3();
  if ('box' in s) box.set(new THREE.Vector3(...s.box).negate(), new THREE.Vector3(...s.box));
  else if ('cyl' in s) box.set(new THREE.Vector3(-s.cyl[0], -s.cyl[1], -s.cyl[0]), new THREE.Vector3(s.cyl[0], s.cyl[1], s.cyl[0]));
  else for (const p of s.hull) box.expandByPoint(new THREE.Vector3(...p));
  return box.applyMatrix4(new THREE.Matrix4().compose(new THREE.Vector3(...(s.pos ?? [0, 0, 0])), new THREE.Quaternion(...(s.quat ?? [0, 0, 0, 1])), ONE));
}

/** The line of sight goes through the box well before it ends. */
function crosses(a: THREE.Vector3, b: THREE.Vector3, { min, max }: THREE.Box3): boolean {
  let near = 0, far = 1 - 0.12 / a.distanceTo(b);
  for (const k of ['x', 'y', 'z'] as const) {
    const d = b[k] - a[k] || 1e-9, s = (min[k] - a[k]) / d, t = (max[k] - a[k]) / d;
    near = Math.max(near, Math.min(s, t)); far = Math.min(far, Math.max(s, t));
  }
  return near < far;
}
