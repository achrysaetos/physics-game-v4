import * as THREE from 'three';
import { ConvexGeometry } from 'three/examples/jsm/geometries/ConvexGeometry.js';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { DataTex, u } from './gl';
import { SEGMENTS, type PersonView, type Segment, type Vec3 } from './frame';

const FINGERS = ['thumb', 'index', 'middle', 'ring', 'little'] as const;
type Finger = (typeof FINGERS)[number];
export interface PersonSpec {
  id: string; height: number;
  joints: Record<Segment, Vec3>;
  tips: Record<string, Vec3>;
  hulls: Record<Segment, Vec3[]>;
  eyes: [Vec3, Vec3];
  fingers: Record<'l' | 'r', Record<Finger, [Vec3, Vec3, Vec3, Vec3]>>;
  finger_axes?: Record<'l' | 'r', Record<Finger, Vec3>>;
}

/** How a garment's blend targets follow the joints; `assets/people/README.md` has the rule. Directions are for the left side. */
export interface FoldDrive {
  reach_m: number;
  hinge: { target: number; parent: string; child: string; rest: Vec3; toward: Vec3; full: number }[];
  reach?: { targets: number[]; parent: string; child: string; sharp: number; keys: Vec3[]; mix: number[][] };
}
const segmentIndex = (name: string, side: 'l' | 'r') => { const i = SEGMENTS.indexOf(name as Segment); return i >= 0 ? i : SEGMENTS.indexOf(`${name}_${side}` as Segment); };
/** Fills `out` with the weights of eight targets on the left half of the garment, then of the same eight on the right. */
export function foldWeights(bones: ArrayLike<number>, drive: FoldDrive, out: number[]): void {
  out.fill(0);
  (['l', 'r'] as const).forEach((side, half) => {
    const mirror = half ? -1 : 1;
    const relative = (parent: string, child: string, rest: Vec3) => {
      const p = segmentIndex(parent, side) * 7 + 3, c = segmentIndex(child, side) * 7 + 3;
      q0.set(bones[p]!, bones[p + 1]!, bones[p + 2]!, bones[p + 3]!).invert().multiply(q1.set(bones[c]!, bones[c + 1]!, bones[c + 2]!, bones[c + 3]!));
      v0.set(rest[0] * mirror, rest[1], rest[2]).applyQuaternion(q0);
      return v0.set(v0.x * mirror, v0.y, v0.z);
    };
    for (const h of drive.hinge) {
      const d = relative(h.parent, h.child, h.rest), angle = Math.atan2(d.dot(v1.set(...h.toward)), d.dot(v2.set(...h.rest)));
      out[half * 8 + h.target] = THREE.MathUtils.clamp(angle / h.full, 0, 1.15);
    }
    const r = drive.reach;
    if (!r) return;
    const d = relative(r.parent, r.child, r.keys[0]!), near = r.keys.map((k) => Math.exp(r.sharp * (d.dot(v1.set(...k)) - 1)));
    r.targets.forEach((t, i) => { out[half * 8 + t] = THREE.MathUtils.clamp(r.mix[i]!.reduce((sum, m, k) => sum + m * near[k]!, 0), 0, 1.1); });
  });
}

const HAND = { l: SEGMENTS.indexOf('hand_l'), r: SEGMENTS.indexOf('hand_r') } as const;
const HEAD = SEGMENTS.indexOf('head');
/** Joints that spread a limb's roll or bend along the skin: helper, parent segment, child segment, and the segment the roll axis points at. */
const HELPERS: readonly (readonly [string, Segment, Segment, Segment | null])[] = (['l', 'r'] as const).flatMap((s) => [
  [`twist_uarm_${s}`, `clav_${s}`, `uarm_${s}`, `farm_${s}`], [`twist_farm_${s}`, `uarm_${s}`, `farm_${s}`, `hand_${s}`],
  [`twist_thigh_${s}`, 'pelvis', `thigh_${s}`, `shank_${s}`], [`bend_shank_${s}`, `thigh_${s}`, `shank_${s}`, null],
] as const);
/** 22 segments, then fingers l/r x five x three joints, then the two eyeballs, then the helpers. */
export const BONE_NAMES: readonly string[] = [
  ...SEGMENTS,
  ...(['l', 'r'] as const).flatMap((s) => FINGERS.flatMap((f) => [0, 1, 2].map((k) => `finger_${s}_${f}_${k}`))),
  'eye_l', 'eye_r', ...HELPERS.map((h) => h[0]),
];
const EYES = BONE_NAMES.indexOf('eye_l');
const CURL: Record<Finger, readonly [number, number, number]> = {
  thumb: [0.35, 0.65, 0.95], index: [1.25, 1.65, 1.05], middle: [1.4, 1.7, 1.1], ring: [1.45, 1.7, 1.1], little: [1.45, 1.65, 1.1],
};
/** The bends of all finger joints as in PersonView, for hands of which only the curl of each finger is known. */
export const bends = (curls: ArrayLike<number>): Float32Array => Float32Array.from({ length: 40 }, (_, i) => Math.min(Math.max(curls[i >> 2] ?? 0, 0), 1.1) * (CURL[FINGERS[(i >> 2) % 5]!][i & 3] ?? 0));
const WIDTH = 256;
/** Belly, ribs and chest, and how far their front comes out with a litre of breath, m. */
const BREATHES = (['abdomen', 'thorax', 'chest'] as const).map((s) => SEGMENTS.indexOf(s)), SWELL = 0.012;

const q0 = new THREE.Quaternion(), q1 = new THREE.Quaternion(), qa = new THREE.Quaternion(), qb = new THREE.Quaternion(), roll = new THREE.Quaternion();
const v0 = new THREE.Vector3(), v1 = new THREE.Vector3(), v2 = new THREE.Vector3();

/** Bone rotations and offsets for everyone, this frame's and the last's, in one texture. */
export class Skeletons {
  private readonly tex = new DataTex(WIDTH, 16);
  readonly uniform = u<THREE.Texture | null>(this.tex.texture);
  private specs: (PersonSpec | null)[] = [];
  private seen = false;
  private readonly spheres: THREE.Sphere[] = [];

  /** A sphere around a whole person this frame. */
  around(person: number): THREE.Sphere | null { return this.spheres[person] ?? null; }

  setPeople(specs: (PersonSpec | null)[]): void {
    this.specs = specs; this.seen = false;
    if (this.tex.ensure(specs.length * WIDTH)) this.uniform.value = this.tex.texture;
  }

  update(people: readonly PersonView[], frozen: boolean): void {
    const d = this.tex.data;
    people.forEach((p, row) => {
      const spec = this.specs[row]; if (!spec) return;
      const base = row * WIDTH * 4, box = new THREE.Box3();
      for (let i = 0; i < SEGMENTS.length; i++) box.expandByPoint(v0.set(p.bones[i * 7]!, p.bones[i * 7 + 1]!, p.bones[i * 7 + 2]!));
      // Skin and cloth reach a hand's length past the last joints: toes, fingertips, the crown.
      box.expandByScalar(0.25).getBoundingSphere((this.spheres[row] ??= new THREE.Sphere()));
      if (this.seen && !frozen) d.copyWithin(base + 512, base, base + 512);
      const put = (b: number, q: THREE.Quaternion, pos: THREE.Vector3, rest: Vec3) => {
        const o = base + b * 8;
        v1.set(...rest).applyQuaternion(q);
        d[o] = q.x; d[o + 1] = q.y; d[o + 2] = q.z; d[o + 3] = q.w;
        d[o + 4] = pos.x - v1.x; d[o + 5] = pos.y - v1.y; d[o + 6] = pos.z - v1.z;
      };
      const seg = (i: number, q: THREE.Quaternion, pos: THREE.Vector3) => {
        const b = p.bones, o = i * 7;
        pos.set(b[o]!, b[o + 1]!, b[o + 2]!); q.set(b[o + 3]!, b[o + 4]!, b[o + 5]!, b[o + 6]!);
      };
      SEGMENTS.forEach((s, i) => { seg(i, q0, v0); put(i, q0, v0, spec.joints[s]); });
      for (const b of BREATHES) d[base + b * 8 + 7] = SWELL * (p.face[11] ?? 0);
      let bone = SEGMENTS.length, finger = 0;
      for (const side of ['l', 'r'] as const) for (const f of FINGERS) {
        const j = spec.fingers[side][f], a = spec.finger_axes?.[side][f] ?? [0, 0, side === 'l' ? -1 : 1];
        const axis = new THREE.Vector3(...a);
        seg(HAND[side], q0, v0);
        const hand = SEGMENTS[HAND[side]]!;
        let from: Vec3 = spec.joints[hand];
        const own = finger++ * 4, aside = new THREE.Vector3(j[1]![0] - j[0]![0], j[1]![1] - j[0]![1], j[1]![2] - j[0]![2]).cross(axis).normalize();
        for (let k = 0; k < 3; k++) {
          const at = j[k]!;
          v0.add(v1.set(at[0] - from[0], at[1] - from[1], at[2] - from[2]).applyQuaternion(q0));
          if (k === 0) q0.multiply(q1.setFromAxisAngle(aside, p.fingers[own + 3] ?? 0));
          q0.multiply(q1.setFromAxisAngle(axis, p.fingers[own + k] ?? 0));
          put(bone++, q0, v0, at);
          from = at;
        }
      }
      spec.eyes.forEach((e, k) => {
        seg(HEAD, q0, v0);
        v0.add(v1.set(e[0] - spec.joints.head[0], e[1] - spec.joints.head[1], e[2] - spec.joints.head[2]).applyQuaternion(q0));
        q0.multiply(q1.setFromEuler(new THREE.Euler(-(p.face[4] ?? 0), p.face[3] ?? 0, 0, 'YXZ')));
        put(EYES + k, q0, v0, e);
      });
      HELPERS.forEach(([, parent, child, toward], k) => {
        const at = spec.joints[child], rel = q1;
        seg(SEGMENTS.indexOf(parent), qa, v0); seg(SEGMENTS.indexOf(child), qb, v0);
        rel.copy(qa).invert().multiply(qb);
        if (toward) {
          const to = spec.joints[toward], a = v1.set(to[0] - at[0], to[1] - at[1], to[2] - at[2]).normalize(), d = a.dot(v2.set(rel.x, rel.y, rel.z));
          roll.set(a.x * d, a.y * d, a.z * d, rel.w).normalize();
          if (roll.w < 0) roll.set(-roll.x, -roll.y, -roll.z, -roll.w);
          qa.multiply(rel).multiply(qb.copy(roll).invert());
        } else roll.copy(rel);
        q0.identity().slerp(roll, 0.5);
        put(EYES + 2 + k, qa.multiply(q0), v0, at);
      });
      if (!this.seen || frozen) d.copyWithin(base + 512, base, base + 512);
    });
    this.seen = people.length > 0;
    this.tex.upload();
  }
  forget(): void { this.seen = false; }
}

/** A body made of the collision hulls, for a person with no skin yet. */
export function hullPerson(spec: PersonSpec): THREE.BufferGeometry {
  const parts = SEGMENTS.map((s, i) => {
    const g = new ConvexGeometry(spec.hulls[s].map((p) => new THREE.Vector3(...p)));
    g.deleteAttribute('uv');
    const n = g.getAttribute('position').count, idx = new Float32Array(n * 4), w = new Float32Array(n * 4);
    for (let k = 0; k < n; k++) { idx[k * 4] = i; w[k * 4] = 1; }
    g.setAttribute('skinIndex', new THREE.BufferAttribute(idx, 4));
    g.setAttribute('skinWeight', new THREE.BufferAttribute(w, 4));
    return g;
  });
  return mergeGeometries(parts)!;
}

/** Capsules that stand for a body when it shades its surroundings: two segments and a radius each. */
export const BODY_CAPSULES: readonly (readonly [Segment, Segment | 'top', number, number])[] = [
  ['pelvis', 'thorax', 0.135, 0.13], ['thorax', 'neck', 0.14, 0.12], ['head', 'top', 0.09, 0.095],
  ['uarm_l', 'farm_l', 0.055, 0.045], ['farm_l', 'hand_l', 0.045, 0.036], ['uarm_r', 'farm_r', 0.055, 0.045], ['farm_r', 'hand_r', 0.045, 0.036],
  ['thigh_l', 'shank_l', 0.085, 0.06], ['shank_l', 'foot_l', 0.058, 0.045], ['foot_l', 'toes_l', 0.045, 0.035],
  ['thigh_r', 'shank_r', 0.085, 0.06], ['shank_r', 'foot_r', 0.058, 0.045], ['foot_r', 'toes_r', 0.045, 0.035],
];
