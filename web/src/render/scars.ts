import * as THREE from 'three';
import type { FrameInput, ScarView } from './frame';
import { STRIDE } from './frame';
import { blockoutLook } from './blockout';
import { Skin } from './skin';
import { Kind, type Batch, type Surface, type SurfaceFactory } from './surfaces';
import { layers, Weld, type Patch } from './weld';

/** The surface a scar was made in. Its texture, tint, baked light and shape run on across the scar. */
interface Host { surface: Surface; object: Kind; skin: Skin | null }
interface Piece { host: Host; patch: Omit<Patch, 'slot'> }
/** A scar fitted to what is drawn: its pieces, and how far each of its cuts stands off the solid that was hit. */
interface Fitted { pieces: Piece[]; seats: number[] }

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

  /** `hosts` are the room's draws and, for each loose body, its own. Returns true when the set of draws changed. */
  update(f: FrameInput, room: readonly Batch[], bodyBatches: (body: number) => readonly Batch[]): boolean {
    const scars = f.scars ?? [];
    if (this.poses.length !== scars.length * 7) this.poses = new Float32Array(scars.length * 7);
    scars.forEach((s, i) => this.place(s, i, f.bodies));
    if (scars.length === this.last.length && scars.every((s, i) => s === this.last[i])) return false;
    this.last = scars.slice();
    const by = new Map<Surface, { key: unknown; patch: () => Patch }[]>([...this.welds.keys()].map((k) => [k, []]));
    scars.forEach((s, slot) => {
      let fit = this.fitted.get(s);
      if (!fit) this.fitted.set(s, (fit = this.fit(s, s.body < 0 ? room : bodyBatches(s.body), f.world.materials[s.material]?.id ?? '')));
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
        this.welds.set(surface, (w = new Weld((g) => this.factory.batch(g, { ...look, twoSided: true, dust: 0 }, { kind: 'slotted', object }), ['uv', 'uv1', 'color'])));
      }
      if (w.sync(items)) changed = true;
    }
    return changed;
  }

  private place(s: ScarView, i: number, bodies: Float32Array): void {
    const F = s.frame, q = new THREE.Quaternion().setFromRotationMatrix(new THREE.Matrix4().makeBasis(vec(F, 3), vec(F, 6), vec(F, 9))), o = vec(F, 0);
    const b = s.body * STRIDE.bodies;
    if (s.body >= 0 && b + 8 <= bodies.length) {
      const bq = new THREE.Quaternion(bodies[b + 4]!, bodies[b + 5]!, bodies[b + 6]!, bodies[b + 7]!);
      o.applyQuaternion(bq).add(vec(bodies, b + 1)); q.premultiply(bq);
    }
    this.poses.set([o.x, o.y, o.z, q.x, q.y, q.z, q.w], i * 7);
  }

  /** How far the drawn face stands off the cut's own plane, once `update` has seen the scar. */
  seat(s: ScarView, cut: number): number { return this.fitted.get(s)?.seats[cut] ?? 0; }

  /** Divides the mesh between the surface it entered and the one it left by. */
  private fit(s: ScarView, hosts: readonly Batch[], material: string): Fitted {
    const n = s.positions.length / 3, all = layers(n, s.layer, s.amount), sky = bytes(s), seats = s.cuts.map(() => 0);
    const reach = s.positions.reduce((m, v, i) => (i % 3 === 2 ? m : Math.max(m, Math.abs(v))), 0.004), front = this.host(hosts, s.frame, s, reach, material);
    seats[0] = front.skin?.at(0, 0).z ?? 0;
    const whole = (h: Host, at: Float32Array) => ({ host: h, patch: { ...this.wear(s, h, at), layer: all, sky, index: s.index } });
    if (!s.through) return { pieces: [whole(front, s.frame)], seats };
    const far = s.cuts.at(-1)!.frame, back = this.host(hosts, far, s, reach, material);
    seats[seats.length - 1] = back.skin?.at(0, 0).z ?? 0;
    if (back.surface === front.surface && !back.skin?.batch.mesh.geometry.hasAttribute('uv')) return { pieces: [whole(front, s.frame)], seats };
    const depth = vec(far, 0).sub(vec(s.frame, 0)).dot(vec(s.frame, 9)), near: number[] = [], other: number[] = [];
    for (let i = 0; i < s.index.length; i += 3) {
      const t = [s.index[i]!, s.index[i + 1]!, s.index[i + 2]!] as const, z = (s.positions[t[0] * 3 + 2]! + s.positions[t[1] * 3 + 2]! + s.positions[t[2] * 3 + 2]!) / 3;
      (z > depth / 2 ? near : other).push(...t);
    }
    return { pieces: [compact({ ...this.wear(s, front, s.frame), layer: all, sky, index: near }, front), compact({ ...this.wear(s, back, far), layer: all, sky, index: other }, back)], seats };
  }

  /** Lays the scar on the drawn surface: every vertex takes its height, its lean, its texture and its light from the point below it. */
  private wear(s: ScarView, h: Host, at: Float32Array): Omit<Patch, 'slot' | 'layer' | 'sky' | 'index'> {
    const n = s.positions.length / 3;
    if (!h.skin) return { positions: s.positions, normals: s.normals };
    const o = vec(at, 0), u = vec(at, 3), v = vec(at, 6), w = vec(at, 9), lo = vec(s.frame, 0), lu = vec(s.frame, 3), lv = vec(s.frame, 6), ln = vec(s.frame, 9);
    const p = new THREE.Vector3(), up = new THREE.Vector3(), Z = new THREE.Vector3(0, 0, 1), lean = new THREE.Quaternion(), out = { positions: new Float32Array(n * 3), normals: new Float32Array(n * 3), uv: new Float32Array(n * 2), uv1: new Float32Array(n * 2), color: new Float32Array(n * 4) };
    const home = (d: THREE.Vector3, to: Float32Array, i: number) => { const x = u.x * d.x + v.x * d.y + w.x * d.z, y = u.y * d.x + v.y * d.y + w.y * d.z, z = u.z * d.x + v.z * d.y + w.z * d.z; to[i * 3] = x * lu.x + y * lu.y + z * lu.z; to[i * 3 + 1] = x * lv.x + y * lv.y + z * lv.z; to[i * 3 + 2] = x * ln.x + y * ln.y + z * ln.z; };
    const away = (a: ArrayLike<number>, i: number) => p.set(0, 0, 0).addScaledVector(lu, a[i * 3]!).addScaledVector(lv, a[i * 3 + 1]!).addScaledVector(ln, a[i * 3 + 2]!);
    const shift = lo.clone().sub(o), nrm = s.normals!;
    for (let i = 0; i < n; i++) {
      away(s.positions, i).add(shift);
      const x = p.dot(u), y = p.dot(v), z = p.dot(w), spot = h.skin.at(x, y);
      p.set(x, y, z + spot.z).sub(up.set(shift.dot(u), shift.dot(v), shift.dot(w))); home(p.clone(), out.positions, i);
      away(nrm, i); lean.setFromUnitVectors(Z, up.set(...spot.n));
      p.set(p.dot(u), p.dot(v), p.dot(w)).applyQuaternion(lean); home(p.clone(), out.normals, i);
      out.uv.set(spot.uv, i * 2); out.uv1.set(spot.uv1, i * 2); out.color.set(spot.tint, i * 4);
    }
    return out;
  }

  private host(hosts: readonly Batch[], frame: Float32Array, s: ScarView, reach: number, name: string): Host {
    const skin = Skin.find(hosts, frame, reach, s.material), object = s.body < 0 ? Kind.Room : Kind.Prop;
    if (skin) return { surface: skin.batch.surface, object, skin };
    let plain = this.plain.get(s.material);
    if (!plain) this.plain.set(s.material, (plain = { mat: s.material, ...blockoutLook(name) }));
    return { surface: plain, object, skin: null };
  }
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
  return { host, patch: { positions: take(p.positions, 3)!, normals: take(p.normals, 3), layer: take(p.layer, 2)!, sky: take(p.sky, 4), uv: take(p.uv, 2), uv1: take(p.uv1, 2), color: take(p.color, 4), index } };
}
