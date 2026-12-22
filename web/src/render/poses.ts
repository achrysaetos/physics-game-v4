import * as THREE from 'three';
import { DataTex, u } from './gl';
import type { Batch } from './surfaces';

/** All copies of a mesh in one frame: how many, the box around their origins, the nearest one to the eye, and whether any moved. */
interface Herd { count: number; low: THREE.Vector3; high: THREE.Vector3; near: number; moved: boolean }
const AXIS = new THREE.Vector3(), TURN = new THREE.Quaternion();

/** A coil that is `from` metres of travel slack and `to` metres full: the travel of one part of a gun along an axis of another. */
export interface Spring { part: number; on: number; axis: readonly [number, number, number]; from: number; to: number }

/**
 * Every rigid moving thing, packed for the GPU: this frame's pose and the last one's, grouped so that
 * all copies of a mesh are one draw.
 */
export class PoseTable {
  private readonly tex = new DataTex(1024, 4);
  readonly uniform = u<THREE.Texture>(this.tex.texture);
  private readonly groups = new Map<string, Batch[]>();
  /** Springs by the key of their mesh. */
  readonly springs = new Map<string, Spring>();
  private cursor = 0;
  private readonly eye = new THREE.Vector3();
  private counts = new Map<string, number>();

  register(key: string, batches: Batch[]): void { this.groups.set(key, [...(this.groups.get(key) ?? []), ...batches]); }
  /** What the eye sees of a mesh. */
  batchesOf(key: string): readonly Batch[] { return this.groups.get(key)?.filter((b) => b.gbuffer) ?? []; }
  has(key: string): boolean { return this.groups.has(key); }
  batches(): Batch[] { return [...this.groups.values()].flat(); }

  /** How far the spring drawn under `key` is squeezed, 0 to 1, in the gun whose poses are `g`. */
  squeeze(key: string, g: Float32Array): number {
    const s = this.springs.get(key); if (!s) return 0;
    const a = s.on * 7, b = s.part * 7;
    AXIS.set(...s.axis).applyQuaternion(TURN.set(g[a + 3]!, g[a + 4]!, g[a + 5]!, g[a + 6]!));
    const run = (g[b]! - g[a]!) * AXIS.x + (g[b + 1]! - g[a + 1]!) * AXIS.y + (g[b + 2]! - g[a + 2]!) * AXIS.z;
    return (run - s.from) / (s.to - s.from);
  }

  begin(eye: THREE.Vector3): void { this.cursor = 0; this.counts.clear(); this.eye.copy(eye); }

  /**
   * Adds `count` items of one kind. `keyOf` names an item's mesh ('' hides it); `now` and `before` hold
   * poses of `stride` floats starting at `offset`.
   */
  add(count: number, keyOf: (i: number) => string, now: Float32Array, before: Float32Array | null, stride: number, offset: number, extra: (i: number) => number, idOf: (i: number) => number = (i) => i): number {
    const first = this.cursor;
    const keys: string[] = new Array(count), herds = new Map<string, Herd>(), p = new THREE.Vector3();
    for (let i = 0; i < count; i++) {
      const k = keyOf(i), s = i * stride + offset; keys[i] = k; if (!k) continue;
      let h = herds.get(k); if (!h) herds.set(k, (h = { count: 0, low: new THREE.Vector3(Infinity, Infinity, Infinity), high: new THREE.Vector3(-Infinity, -Infinity, -Infinity), near: Infinity, moved: !before }));
      p.set(now[s]!, now[s + 1]!, now[s + 2]!); h.count++; h.low.min(p); h.high.max(p); h.near = Math.min(h.near, p.distanceTo(this.eye));
      if (before && !h.moved) for (let j = 0; j < 7; j++) if (Math.abs(now[s + j]! - (before[s + j] ?? 1e9)) > 1e-5) h.moved = true;
    }
    const at = new Map<string, number>();
    for (const [k, h] of herds) {
      const n = h.count;
      at.set(k, this.cursor);
      for (const b of this.groups.get(k) ?? []) {
        const g = b.mesh.geometry as THREE.InstancedBufferGeometry; if (!g.boundingSphere) g.computeBoundingSphere();
        const reach = g.boundingSphere!.center.length() + g.boundingSphere!.radius, s = (b.bounds ??= new THREE.Sphere());
        b.base.value = this.cursor; g.instanceCount = n; b.near = h.near - reach; b.rest = h.moved ? 0 : b.rest + 1;
        s.center.addVectors(h.low, h.high).multiplyScalar(0.5); s.radius = h.low.distanceTo(h.high) / 2 + reach;
      }
      this.counts.set(k, n);
      this.cursor += n;
    }
    if (this.tex.ensure(this.cursor * 4)) this.uniform.value = this.tex.texture;
    const d = this.tex.data;
    for (let i = 0; i < count; i++) {
      const k = keys[i]!; if (!k) continue;
      const slot = at.get(k)!; at.set(k, slot + 1);
      const o = slot * 16, s = i * stride + offset, prev = before && s + 7 <= before.length ? before : now;
      d[o] = now[s]!; d[o + 1] = now[s + 1]!; d[o + 2] = now[s + 2]!; d[o + 3] = idOf(i);
      for (let j = 0; j < 4; j++) { d[o + 4 + j] = now[s + 3 + j]!; d[o + 12 + j] = prev[s + 3 + j]!; }
      d[o + 8] = prev[s]!; d[o + 9] = prev[s + 1]!; d[o + 10] = prev[s + 2]!; d[o + 11] = extra(i);
    }
    return first;
  }

  end(): void {
    for (const [k, batches] of this.groups) for (const b of batches) b.hidden = !this.counts.has(k);
    this.tex.upload();
  }
}
