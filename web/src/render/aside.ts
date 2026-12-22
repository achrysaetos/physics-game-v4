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
/** They go once this much of a person is behind them, and stay away until it is less than the second. */
const HIDDEN = 0.3, SEEN = 0.12;
/** What is left standing of them, m, and how far above them things may lie that go with them. */
const STUMP = 0.06, ON_TOP = 0.3;
/** How many can be gone at once, as in globals.glsl. */
const GONE = 6;

/** Where the limbs of the people who are watched are. */
export function limbs(watch: readonly number[], { people }: FrameInput): Vec3[] {
  return watch.flatMap((who) => {
    const b = people[who]?.bones;
    return b ? LIMBS.map(([i, j]): Vec3 => [(b[i * 7]! + b[j * 7]!) / 2, (b[i * 7 + 1]! + b[j * 7 + 1]!) / 2, (b[i * 7 + 2]! + b[j * 7 + 2]!) / 2]) : [];
  });
}

/**
 * Loose things as big as a bench, cut down to a stump with all that lies on them while they stand between the lens and somebody who is watched. Only
 * the eye misses them: their shadows stay.
 */
export class Aside {
  private readonly lo = Array.from({ length: GONE }, () => new THREE.Vector4());
  private readonly hi = Array.from({ length: GONE }, () => new THREE.Vector4());
  private readonly n = u(0);
  readonly uniforms: Uniforms = { uGoneLo: u(this.lo), uGoneHi: u(this.hi), uGoneN: this.n };
  /** Per mesh, its solid parts in its own axes. */
  private shapes: (THREE.Box3[] | null)[] = [];
  /** By place in `bodies`: 0 stands, 1 is gone. */
  private readonly gone = new Map<number, number>();
  private readonly q = new THREE.Quaternion();
  private readonly from = new THREE.Vector3();
  private readonly to = new THREE.Vector3();

  setWorld(world: WorldDefs): void {
    const props = new Map([world.room, ...(world.areas ?? [])].flatMap((r) => r.props.map((p) => [p.mesh, p] as const)));
    this.gone.clear();
    this.shapes = world.bodyMeshes.map((name) => {
      const p = props.get(name), boxes = p && p.mass >= HEAVY ? (p.shapes ?? []).map(around) : [], size = boxes.reduce((all, b) => all.union(b), new THREE.Box3()).getSize(new THREE.Vector3());
      return Math.max(size.x, size.y, size.z) < WIDE || !boxes.length ? null : boxes;
    });
  }

  /** `soon` is how much of the way things go in this picture. True while one is still on its way. */
  update(eye: THREE.Vector3, watch: readonly number[], frame: FrameInput, soon: number): boolean {
    const all = limbs(watch, frame), { bodies } = frame, hides = new Map<number, number[]>();
    for (let o = 0; o < bodies.length; o += STRIDE.bodies) {
      const boxes = this.shapes[bodies[o]!];
      if (!boxes) continue;
      this.q.set(-bodies[o + 4]!, -bodies[o + 5]!, -bodies[o + 6]!, bodies[o + 7]!);
      const into = (v: THREE.Vector3) => v.set(v.x - bodies[o + 1]!, v.y - bodies[o + 2]!, v.z - bodies[o + 3]!).applyQuaternion(this.q);
      into(this.from.copy(eye));
      const behind = all.flatMap((p, k) => { into(this.to.set(...p)); return boxes.some((b) => crosses(this.from, this.to, b)) ? [k] : []; });
      if (behind.length) hides.set(o, behind);
    }
    const open = new Set(watch.flatMap((_, w) => {
      const mine = [...hides].map(([o, ks]) => [o, ks.filter((k) => Math.floor(k / LIMBS.length) === w)] as const).filter(([, ks]) => ks.length);
      const share = [...new Set(mine.flatMap(([, ks]) => ks))].reduce((n, k) => n + LIMBS[k % LIMBS.length]![2], 0) / WHOLE;
      return mine.filter(([o]) => share > (this.gone.has(o) ? SEEN : HIDDEN)).map(([o]) => o);
    }));
    for (const o of open) if (!this.gone.has(o)) this.gone.set(o, 0);

    let moves = false, n = 0;
    const box = new THREE.Box3(), pose = new THREE.Matrix4();
    for (const [o, was] of this.gone) {
      const d = +open.has(o) - was, now = Math.abs(d) < 2e-3 ? was + d : was + d * soon, boxes = this.shapes[bodies[o]!];
      moves ||= now !== was;
      if (now > 0 && boxes) this.gone.set(o, now); else { this.gone.delete(o); continue; }
      if (n === GONE) continue;
      pose.compose(new THREE.Vector3(bodies[o + 1], bodies[o + 2], bodies[o + 3]), new THREE.Quaternion(bodies[o + 4], bodies[o + 5], bodies[o + 6], bodies[o + 7]), ONE);
      box.makeEmpty();
      for (const b of boxes) box.union(b.clone().applyMatrix4(pose));
      this.lo[n]!.set(box.min.x - 0.02, THREE.MathUtils.lerp(box.max.y + ON_TOP, box.min.y + STUMP, now), box.min.z - 0.02, 0);
      this.hi[n++]!.set(box.max.x + 0.02, box.max.y + ON_TOP, box.max.z + 0.02, 0);
    }
    this.n.value = n;
    return moves;
  }

  /** Everything stands, for pictures that are not the player's. */
  whole(): void { this.n.value = 0; }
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
