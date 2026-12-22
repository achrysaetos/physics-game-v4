import * as THREE from 'three';
import type { FrameInput, ScarView } from './frame';
import { STRIDE } from './frame';
import { blockoutLook } from './blockout';
import { Kind, type Batch, type Surface, type SurfaceFactory } from './surfaces';
import { layers, Weld, type Patch } from './weld';

/** The surface a scar was made in. Its texture, tint and baked light run on across the scar as an affine map. */
interface Host { surface: Surface; object: Kind; uv: Affine | null; uv1: Affine | null; tint: readonly number[] | null }
/** Value at the frame's origin, then change per metre along u and along v. */
type Affine = readonly [readonly [number, number], readonly [number, number], readonly [number, number]];
interface Piece { host: Host; patch: Omit<Patch, 'slot'> }

/**
 * Holes, craters and dents as real geometry. The flat face has the scar's outline cut from it in every pass
 * (see `MarkTable`), and the scar's own mesh fills the gap, wearing the look of the surface it was made in.
 */
export class Scars {
  static readonly KEY = 'scars';
  private readonly welds = new Map<Surface, Weld>();
  private readonly pieces = new WeakMap<ScarView, Piece[]>();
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
      let parts = this.pieces.get(s);
      if (!parts) this.pieces.set(s, (parts = this.split(s, s.body < 0 ? room : bodyBatches(s.body), f.world.materials[s.material]?.id ?? '')));
      for (const p of parts) {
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

  /** Divides the mesh between the surface it entered and the one it left by. */
  private split(s: ScarView, hosts: readonly Batch[], material: string): Piece[] {
    const n = s.positions.length / 3, front = this.host(hosts, s.frame, s.material, material, s.body);
    const layer = layers(n, s.layer, s.amount);
    if (!s.back) return [{ host: front, patch: { ...this.wear(s, front, s.frame), layer, index: s.index } }];
    const back = this.host(hosts, s.back.frame, s.material, material, s.body);
    if (back.surface === front.surface && !back.uv) return [{ host: front, patch: { ...this.wear(s, front, s.frame), layer, index: s.index } }];
    const depth = vec(s.back.frame, 0).sub(vec(s.frame, 0)).dot(vec(s.frame, 9)), near: number[] = [], far: number[] = [];
    for (let i = 0; i < s.index.length; i += 3) {
      const t = [s.index[i]!, s.index[i + 1]!, s.index[i + 2]!] as const, z = (s.positions[t[0] * 3 + 2]! + s.positions[t[1] * 3 + 2]! + s.positions[t[2] * 3 + 2]!) / 3;
      (z > depth / 2 ? near : far).push(...t);
    }
    return [compact({ ...this.wear(s, front, s.frame), layer, index: near }, front), compact({ ...this.wear(s, back, s.back.frame, s.frame), layer, index: far }, back)];
  }

  /** Vertex data that continues the host surface over the scar. `at` is where the host was found, `local` what positions are relative to. */
  private wear(s: ScarView, h: Host, at: Float32Array, local: Float32Array = at): Omit<Patch, 'slot' | 'layer' | 'index'> {
    const n = s.positions.length / 3, o = vec(at, 0), u = vec(at, 3), v = vec(at, 6), lo = vec(local, 0), lu = vec(local, 3), lv = vec(local, 6), ln = vec(local, 9), p = new THREE.Vector3();
    const map = (a: Affine | null) => {
      if (!a) return undefined;
      const out = new Float32Array(n * 2);
      for (let i = 0; i < n; i++) {
        p.copy(lo).addScaledVector(lu, s.positions[i * 3]!).addScaledVector(lv, s.positions[i * 3 + 1]!).addScaledVector(ln, s.positions[i * 3 + 2]!).sub(o);
        const x = p.dot(u), y = p.dot(v);
        out[i * 2] = a[0][0] + x * a[1][0] + y * a[2][0]; out[i * 2 + 1] = a[0][1] + x * a[1][1] + y * a[2][1];
      }
      return out;
    };
    let color: Float32Array | undefined;
    if (h.tint) { color = new Float32Array(n * 4); for (let i = 0; i < n; i++) color.set(h.tint, i * 4); }
    return { positions: s.positions, normals: s.normals, uv: map(h.uv), uv1: map(h.uv1), color };
  }

  private host(hosts: readonly Batch[], frame: Float32Array, mat: number, name: string, body: number): Host {
    const o = vec(frame, 0), n = vec(frame, 9), ray = new THREE.Raycaster(o.clone().addScaledVector(n, 0.02), n.clone().negate(), 0, 0.05);
    let best: { d: number; batch: Batch; face: THREE.Face } | null = null;
    const probe = new THREE.Mesh();
    probe.material = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide });
    for (const b of hosts) {
      probe.geometry = b.mesh.geometry; if (b.placement.kind === 'static') probe.matrixWorld.copy(b.mesh.matrixWorld); else probe.matrixWorld.identity();
      for (const hit of ray.intersectObject(probe, false)) {
        const d = Math.abs(hit.distance - 0.02) + (b.surface.mat === mat ? 0 : 0.004);
        if (hit.face && Math.abs(hit.face.normal.dot(n)) > 0.7 && (!best || d < best.d)) best = { d, batch: b, face: hit.face };
      }
    }
    const object = body < 0 ? Kind.Room : Kind.Prop;
    if (!best) {
      let s = this.plain.get(mat);
      if (!s) this.plain.set(mat, (s = { mat, ...blockoutLook(name) }));
      return { surface: s, object, uv: null, uv1: null, tint: null };
    }
    const g = best.batch.mesh.geometry, { a, b, c } = best.face, m = best.batch.placement.kind === 'static' ? best.batch.mesh.matrixWorld : new THREE.Matrix4();
    const pos = g.getAttribute('position'), P = [a, b, c].map((i) => new THREE.Vector3().fromBufferAttribute(pos, i).applyMatrix4(m).sub(o));
    const u = vec(frame, 3), v = vec(frame, 6), X = P.map((p) => [p.dot(u), p.dot(v)] as const);
    const affine = (name_: string): Affine | null => {
      const t = g.getAttribute(name_); if (!t) return null;
      const T = [a, b, c].map((i) => [t.getX(i), t.getY(i)] as const);
      const e1 = [X[1]![0] - X[0]![0], X[1]![1] - X[0]![1]] as const, e2 = [X[2]![0] - X[0]![0], X[2]![1] - X[0]![1]] as const, det = e1[0] * e2[1] - e1[1] * e2[0];
      if (Math.abs(det) < 1e-12) return null;
      const du = [0, 1].map((k) => { const d1 = T[1]![k]! - T[0]![k]!, d2 = T[2]![k]! - T[0]![k]!; return [(d1 * e2[1] - d2 * e1[1]) / det, (d2 * e1[0] - d1 * e2[0]) / det] as const; });
      const at = [0, 1].map((k) => T[0]![k]! - X[0]![0] * du[k]![0] - X[0]![1] * du[k]![1]);
      return [[at[0]!, at[1]!], [du[0]![0], du[1]![0]], [du[0]![1], du[1]![1]]];
    };
    const col = g.getAttribute('color');
    return { surface: best.batch.surface, object, uv: affine('uv'), uv1: affine('uv1'), tint: col ? [col.getX(a), col.getY(a), col.getZ(a), best.batch.surface.looks ? col.getW(a) : 1] : null };
  }
}

const vec = (a: ArrayLike<number>, i: number) => new THREE.Vector3(a[i], a[i + 1], a[i + 2]);

/** Keeps only the vertices its triangles use. */
function compact(p: Omit<Patch, 'slot'>, host: Host): Piece {
  const map = new Map<number, number>(), index = new Uint32Array(p.index.length);
  for (let i = 0; i < p.index.length; i++) { const v = p.index[i]!; let k = map.get(v); if (k === undefined) map.set(v, (k = map.size)); index[i] = k; }
  const take = (a: Float32Array | undefined, size: number) => {
    if (!a) return undefined;
    const out = new Float32Array(map.size * size);
    for (const [from, to] of map) for (let k = 0; k < size; k++) out[to * size + k] = a[from * size + k]!;
    return out;
  };
  return { host, patch: { positions: take(p.positions, 3)!, normals: take(p.normals, 3), layer: take(p.layer, 2)!, uv: take(p.uv, 2), uv1: take(p.uv1, 2), color: take(p.color, 4), index } };
}
