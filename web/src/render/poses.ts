import * as THREE from 'three';
import { DataTex, u } from './gl';
import type { Batch } from './surfaces';

const LOW = new THREE.Vector3(), HIGH = new THREE.Vector3(), POINT = new THREE.Vector3();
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
  private counts = new Map<string, number>();

  register(key: string, batches: Batch[]): void { this.groups.set(key, [...(this.groups.get(key) ?? []), ...batches]); }
  batchesOf(key: string): readonly Batch[] { return this.groups.get(key) ?? []; }
  has(key: string): boolean { return this.groups.has(key); }
  batches(): Batch[] { return [...this.groups.values()].flat(); }

  /** Puts a sphere around every copy of a mesh. */
  private surround(key: string, count: number, keyOf: (i: number) => string, now: Float32Array, stride: number, offset: number): void {
    const list = this.groups.get(key); if (!list?.length) return;
    LOW.setScalar(Infinity); HIGH.setScalar(-Infinity);
    for (let i = 0; i < count; i++) if (keyOf(i) === key) { const s = i * stride + offset; POINT.set(now[s]!, now[s + 1]!, now[s + 2]!); LOW.min(POINT); HIGH.max(POINT); }
    for (const b of list) {
      const g = b.mesh.geometry; if (!g.boundingSphere) g.computeBoundingSphere();
      const own = g.boundingSphere!; b.bounds ??= new THREE.Sphere();
      b.bounds.center.addVectors(LOW, HIGH).multiplyScalar(0.5); b.bounds.radius = LOW.distanceTo(HIGH) / 2 + own.center.length() + own.radius;
    }
  }

  /** How far the spring drawn under `key` is squeezed, 0 to 1, in the gun whose poses are `g`. */
  squeeze(key: string, g: Float32Array): number {
    const s = this.springs.get(key); if (!s) return 0;
    const a = s.on * 7, b = s.part * 7;
    AXIS.set(...s.axis).applyQuaternion(TURN.set(g[a + 3]!, g[a + 4]!, g[a + 5]!, g[a + 6]!));
    const run = (g[b]! - g[a]!) * AXIS.x + (g[b + 1]! - g[a + 1]!) * AXIS.y + (g[b + 2]! - g[a + 2]!) * AXIS.z;
    return (run - s.from) / (s.to - s.from);
  }

  begin(): void { this.cursor = 0; this.counts.clear(); }

  /**
   * Adds `count` items of one kind. `keyOf` names an item's mesh ('' hides it); `now` and `before` hold
   * poses of `stride` floats starting at `offset`.
   */
  add(count: number, keyOf: (i: number) => string, now: Float32Array, before: Float32Array | null, stride: number, offset: number, extra: (i: number) => number, idOf: (i: number) => number = (i) => i): number {
    const first = this.cursor;
    const keys: string[] = new Array(count), sizes = new Map<string, number>();
    for (let i = 0; i < count; i++) { const k = keyOf(i); keys[i] = k; if (k) sizes.set(k, (sizes.get(k) ?? 0) + 1); }
    const at = new Map<string, number>();
    for (const [k, n] of sizes) {
      at.set(k, this.cursor);
      for (const b of this.groups.get(k) ?? []) { b.base.value = this.cursor; (b.mesh.geometry as THREE.InstancedBufferGeometry).instanceCount = n; }
      this.counts.set(k, n);
      this.cursor += n;
    }
    for (const k of sizes.keys()) this.surround(k, count, (i) => keys[i]!, now, stride, offset);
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
