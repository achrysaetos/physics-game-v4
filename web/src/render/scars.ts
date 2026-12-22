import * as THREE from 'three';
import type { FrameInput, ScarView } from './frame';
import { STRIDE } from './frame';
import { blockoutLook } from './blockout';
import { Skin } from './skin';
import { Kind, type Batch, type Surface, type SurfaceFactory } from './surfaces';
import { layers, Weld, type Patch } from './weld';

/** The surface a scar was made in. Its texture, tint, baked light and shape run on across the scar. */
interface Host { surface: Surface; object: Kind; skin: Skin | null; frame: Float32Array }
interface Piece { host: Host; patch: Omit<Patch, 'slot'> }
/** A scar fitted to what is drawn: its pieces, and the frame each of its cuts has there. The first is the scar's own. */
interface Fitted { pieces: Piece[]; frames: Float32Array[] }

/**
 * Holes, craters and dents as real geometry. The flat face has the scar's outline cut from it in every pass
 * (see `MarkTable`), and the scar's own mesh fills the gap, wearing the look of the surface it was made in.
 */
export class Scars {
  static readonly KEY = 'scars';
  private readonly welds = new Map<Surface, Weld>();
  private readonly fitted = new WeakMap<ScarView, Fitted>();
  private readonly plain = new Map<number, Surface>();
  private last: readonly ScarView[] = [];
  /** Poses of the scars, 7 each, rebuilt every frame because loose things carry theirs along. */
  poses = new Float32Array(0);

  constructor(private readonly factory: SurfaceFactory) {}

  batches(): Batch[] { return [...this.welds.values()].flatMap((w) => w.batches); }
  setBase(base: number): void { for (const b of this.batches()) b.base.value = base; }
  /** Forgets everything: the surfaces it copied belong to another world. */
  clear(): void { this.welds.clear(); this.last = []; }

  /** `hosts` are the draws of a loose body, or of the room for -1. Returns true when the set of draws changed. */
  update(f: FrameInput, hosts: (body: number) => readonly Batch[]): boolean {
    const scars = f.scars ?? [];
    if (this.poses.length !== scars.length * 7) this.poses = new Float32Array(scars.length * 7);
    scars.forEach((s, i) => this.place(s, i, f.bodies));
    if (scars.length === this.last.length && scars.every((s, i) => s === this.last[i])) return false;
    this.last = scars.slice();
    const by = new Map<Surface, { key: unknown; patch: () => Patch }[]>([...this.welds.keys()].map((k) => [k, []]));
    scars.forEach((s, slot) => {
      let fit = this.fitted.get(s);
      if (!fit) this.fitted.set(s, (fit = this.fit(s, hosts(s.body), f.world.materials[s.material]?.id ?? '')));
      for (const p of fit.pieces) {
        const l = by.get(p.host.surface) ?? []; by.set(p.host.surface, l);
        l.push({ key: p, patch: () => ({ slot, ...p.patch }) });
      }
    });
    let changed = false;
    for (const [surface, items] of by) {
      let w = this.welds.get(surface);
      if (!w) {
        const object = items.length && (items[0]!.key as Piece).host.object === Kind.Prop ? Kind.Prop : Kind.Room;
        const { cut: _, morph: _m, ...look } = surface;
        this.welds.set(surface, (w = new Weld((g) => this.factory.batch(g, { ...look, twoSided: true, dust: 0 }, { kind: 'slotted', object }), ['uv', 'uv1', 'farLight', 'color'])));
      }
      if (w.sync(items)) changed = true;
    }
    return changed;
  }

  private place(s: ScarView, i: number, bodies: Float32Array): void {
    const F = this.drawn(s, 0), q = new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(vec(F, 3), vec(F, 6), vec(F, 9))), o = vec(F, 0);
    const b = s.body * STRIDE.bodies;
    if (s.body >= 0 && b + 8 <= bodies.length) {
      const bq = new THREE.Quaternion(bodies[b + 4]!, bodies[b + 5]!, bodies[b + 6]!, bodies[b + 7]!);
      o.applyQuaternion(bq).add(vec(bodies, b + 1)); q.premultiply(bq);
    }
    this.poses.set([o.x, o.y, o.z, q.x, q.y, q.z, q.w], i * 7);
  }

  /** Where a cut lies on the drawn face, once `update` has seen the scar. */
  drawn(s: ScarView, cut: number): Float32Array { return this.fitted.get(s)?.frames[cut] ?? s.cuts[cut]?.frame ?? s.frame; }

  /** Divides the mesh between the surface it entered and the one it left by: each takes what looks its way, and the walls of the hole down to the middle. */
  private fit(s: ScarView, hosts: readonly Batch[], material: string): Fitted {
    const n = s.positions.length / 3, layer = layers(n, s.layer, s.amount), sky = bytes(s), frames = s.cuts.map((k) => k.frame);
    const reach = s.positions.reduce((m, v, i) => (i % 3 === 2 ? m : Math.max(m, Math.abs(v))), 0.004), front = this.host(hosts, s.frame, s, reach, material);
    const at = (frames[0] = front.frame), whole = () => [{ host: front, patch: { ...this.wear(s, front, at, at), layer, sky, index: s.index } }];
    if (!s.through) return { pieces: whole(), frames };
    const far = s.cuts.at(-1)!.frame, back = this.host(hosts, far, s, reach, material);
    frames[frames.length - 1] = back.frame;
    if (back.surface === front.surface && !back.skin?.batch.mesh.geometry.hasAttribute('uv')) return { pieces: whole(), frames };
    const depth = vec(far, 0).sub(vec(s.frame, 0)).dot(vec(s.frame, 9)), near: number[] = [], other: number[] = [];
    for (let i = 0; i < s.index.length; i += 3) {
      const t = [s.index[i]!, s.index[i + 1]!, s.index[i + 2]!] as const, sum = (a: ArrayLike<number>) => a[t[0] * 3 + 2]! + a[t[1] * 3 + 2]! + a[t[2] * 3 + 2]!, up = sum(s.normals!);
      ((Math.abs(up) > 0.6 ? up : sum(s.positions) / 3 - depth / 2) > 0 ? near : other).push(...t);
    }
    return { pieces: [compact({ ...this.wear(s, front, at, at), layer, sky, index: near }, front), compact({ ...this.wear(s, back, back.frame, at), layer, sky, index: other }, back)], frames };
  }

  /**
   * Lays the scar on the drawn surface: every vertex takes its height, its lean, its texture and its light from the point
   * below it. `at` is the frame of the face it is laid on, `home` the one its vertices are counted in.
   */
  private wear(s: ScarView, h: Host, at: Float32Array, home: Float32Array): Omit<Patch, 'slot' | 'layer' | 'sky' | 'index'> {
    const n = s.positions.length / 3;
    if (!h.skin) return { positions: s.positions, normals: s.normals };
    const Z = new THREE.Vector3(0, 0, 1), p = new THREE.Vector3(), d = new THREE.Vector3(), up = new THREE.Vector3(), lean = new THREE.Quaternion();
    const base = (F: ArrayLike<number>) => new THREE.Matrix4().makeBasis(vec(F, 3), vec(F, 6), vec(F, 9)).setPosition(vec(F, 0));
    const into = base(at).invert().multiply(base(home)), back = into.clone().invert();
    const flat = plane(s, h.skin), deepest = Math.max(1e-6, -s.positions.reduce((m, v, i) => (i % 3 === 2 ? Math.min(m, v) : m), 0));
    const out = { positions: new Float32Array(n * 3), normals: new Float32Array(n * 3), uv: new Float32Array(n * 2), uv1: new Float32Array(n * 2), farLight: new Float32Array(n * 3), color: new Float32Array(n * 4) };
    for (let i = 0; i < n; i++) {
      p.fromArray(s.positions, i * 3).applyMatrix4(into);
      const spot = h.skin.at(p.x, p.y);
      // The rim lies on the drawn face. Deeper down the break no longer knows of the face's corners and swells: it runs under them.
      p.z += spot.z + smooth(0.02, 0.4, -p.z / deepest) * Math.min(flat(p.x, p.y) - spot.z, 0);
      p.applyMatrix4(back).toArray(out.positions, i * 3);
      d.fromArray(s.normals!, i * 3).transformDirection(into).applyQuaternion(lean.setFromUnitVectors(Z, up.set(...spot.n))).transformDirection(back).toArray(out.normals, i * 3);
      out.uv.set(spot.uv, i * 2); out.uv1.set(spot.uv1, i * 2); out.farLight.set(spot.far, i * 3); out.color.set(spot.tint, i * 4);
    }
    return out;
  }

  /** The surface drawn where a face was hit, and the frame of the hit moved onto it and turned to lie flat on it. */
  private host(hosts: readonly Batch[], frame: Float32Array, s: ScarView, reach: number, name: string): Host {
    const object = s.body < 0 ? Kind.Room : Kind.Prop;
    let skin = Skin.find(hosts, frame, reach, s.material);
    if (skin) {
      const spot = skin.at(0, 0), u = vec(frame, 3), v = vec(frame, 6), w = vec(frame, 9), o = vec(frame, 0).addScaledVector(w, spot.z);
      if (spot.n[2] < 0.985) {
        // The simulation's solid is plainer than the thing drawn: a box round a barrel. The scar belongs on the barrel.
        w.multiplyScalar(spot.n[2]).addScaledVector(u, spot.n[0]).addScaledVector(v, spot.n[1]).normalize();
        u.addScaledVector(w, -u.dot(w)).normalize(); v.crossVectors(w, u);
      }
      const seated = new Float32Array([...o, ...u, ...v, ...w]);
      skin = Skin.find([skin.batch], seated, reach, s.material) ?? skin;
      skin.settle(s.cuts[0]?.outline ?? []);
      return { surface: skin.batch.surface, object, skin, frame: seated };
    }
    let plain = this.plain.get(s.material);
    if (!plain) this.plain.set(s.material, (plain = { mat: s.material, ...blockoutLook(name) }));
    return { surface: plain, object, skin: null, frame };
  }
}

const smooth = (a: number, b: number, x: number) => { const t = Math.min(Math.max((x - a) / (b - a), 0), 1); return t * t * (3 - 2 * t); };
/** The plane that comes nearest to the drawn face along the rim of a cut. */
function plane(s: ScarView, skin: Skin): (x: number, y: number) => number {
  const o = s.cuts[0]?.outline ?? [], n = o.length / 2;
  let xx = 1e-12, yy = 1e-12, xy = 0, xz = 0, yz = 0, mx = 0, my = 0, mz = 0;
  const z = Array.from({ length: n }, (_, i) => skin.at(o[i * 2]!, o[i * 2 + 1]!).z);
  for (let i = 0; i < n; i++) { mx += o[i * 2]! / n; my += o[i * 2 + 1]! / n; mz += z[i]! / n; }
  for (let i = 0; i < n; i++) { const x = o[i * 2]! - mx, y = o[i * 2 + 1]! - my, d = z[i]! - mz; xx += x * x; yy += y * y; xy += x * y; xz += x * d; yz += y * d; }
  const det = xx * yy - xy * xy, a = (xz * yy - yz * xy) / det, b = (yz * xx - xz * xy) / det;
  return (x, y) => mz + a * (x - mx) + b * (y - my);
}

/** Which way light gets in, and in the fourth byte how deep below the face a vertex lies, 0.2 mm a step. */
function bytes(s: ScarView): Uint8Array {
  const n = s.positions.length / 3, out = new Uint8Array(n * 4);
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < 3; k++) out[i * 4 + k] = s.sky?.[i * 3 + k] ?? (k === 2 ? 254 : 127);
    out[i * 4 + 3] = Math.min(Math.max(Math.round(-s.positions[i * 3 + 2]! * 5000), 0), 255);
  }
  return out;
}

const vec = (a: ArrayLike<number>, i: number) => new THREE.Vector3(a[i], a[i + 1], a[i + 2]);

/** Keeps only the vertices its triangles use. */
function compact(p: Omit<Patch, 'slot'>, host: Host): Piece {
  const map = new Map<number, number>(), index = new Uint32Array(p.index.length);
  for (let i = 0; i < p.index.length; i++) { const v = p.index[i]!; let k = map.get(v); if (k === undefined) map.set(v, (k = map.size)); index[i] = k; }
  const take = <T extends Float32Array | Uint8Array>(a: T | undefined, size: number): T | undefined => {
    if (!a) return undefined;
    const out = new (a.constructor as new (n: number) => T)(map.size * size);
    for (const [from, to] of map) for (let k = 0; k < size; k++) out[to * size + k] = a[from * size + k]!;
    return out;
  };
  return { host, patch: { positions: take(p.positions, 3)!, normals: take(p.normals, 3), layer: take(p.layer, 2)!, sky: take(p.sky, 4), uv: take(p.uv, 2), uv1: take(p.uv1, 2), farLight: take(p.farLight, 3), color: take(p.color, 4), index } };
}
