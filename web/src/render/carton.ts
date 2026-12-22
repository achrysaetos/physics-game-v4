import * as THREE from 'three';
import type { PropShape } from './frame';

/** Floats in a row of `folds`: which body's mesh, what is left of its width, height and depth, how far each flap is bent. */
const ROW = 8;
/** Cuts per side of the box, so that its walls can crease. */
const CUTS = 7;
/** The farthest a creased wall stands out of line, m. */
const BUCKLE = 0.013;

interface Panel { pos: THREE.Vector3; turn: THREE.Quaternion; half: THREE.Vector3; flat: 0 | 1 | 2; flap: { crease: THREE.Vector3; axis: THREE.Vector3; /** Along the flap from its crease. */ up: THREE.Vector3; /** How far it leans out before anything bends it. */ lean: number; at: number } | null }
interface Part { geometry: THREE.BufferGeometry; rest: Float32Array; normals: Float32Array; panel: Uint8Array; /** Printed on: lies on the board. */ label: Uint8Array }

const AXES = [0, 1, 2] as const, p = new THREE.Vector3(), q = new THREE.Quaternion();
/** A folded strip seen from its end: up, down, up, and back in line at both ends. */
const crease = (t: number): number => 1 - 4 * Math.abs((((t * 1.5 + 0.75) % 1) + 1) % 1 - 0.5);

/** Cuts every triangle along planes across the box, so that flat boards have something to crease at. Keep it from `coarsen`, which sees flat boards and joins them up again. */
export function cutUp(g: THREE.BufferGeometry, shapes: readonly PropShape[]): THREE.BufferGeometry {
  const size = extent(shapes), names = Object.keys(g.attributes), sizes = names.map((n) => g.getAttribute(n).itemSize), at = names.indexOf('position');
  const start = sizes.map((_, k) => sizes.slice(0, k).reduce((s, x) => s + x, 0)), P = start[at]!, wide = sizes.reduce((s, x) => s + x, 0);
  type V = number[];
  const index = g.index ? Array.from(g.index.array) : Array.from({ length: g.getAttribute('position').count }, (_, i) => i);
  const read = (i: number): V => names.flatMap((n, k) => Array.from({ length: sizes[k]! }, (_, c) => g.getAttribute(n).getComponent(i, c)));
  let tris: V[][] = [];
  for (let i = 0; i < index.length; i += 3) tris.push([read(index[i]!), read(index[i + 1]!), read(index[i + 2]!)]);
  const planes = AXES.flatMap((a) => Array.from({ length: CUTS - 1 }, (_, k) => [a, size[a]! * ((k + 1) / CUTS - (a === 1 ? 0 : 0.5))] as const));
  for (const [axis, to] of planes) {
    const next: V[][] = [];
    for (const t of tris) {
      const d = t.map((v) => v[P + axis]! - to), over = d.filter((x) => x > 1e-6).length, under = d.filter((x) => x < -1e-6).length;
      if (!over || !under) { next.push(t); continue; }
      const sides: [V[], V[]] = [[], []];
      for (let k = 0; k < 3; k++) {
        const a = t[k]!, b = t[(k + 1) % 3]!, da = d[k]!, db = d[(k + 1) % 3]!;
        if (da >= -1e-6) sides[0].push(a);
        if (da <= 1e-6) sides[1].push(a);
        if ((da > 1e-6 && db < -1e-6) || (da < -1e-6 && db > 1e-6)) { const s = da / (da - db), m = a.map((x, c) => x + (b[c]! - x) * s); sides[0].push(m); sides[1].push(m); }
      }
      for (const s of sides) for (let k = 2; k < s.length; k++) next.push([s[0]!, s[k - 1]!, s[k]!]);
    }
    tris = next;
  }
  const ids = new Map<string, number>(), flat: number[] = [], list: number[] = [];
  for (const v of tris.flat()) {
    const key = v.map((x) => x.toFixed(5)).join();
    let id = ids.get(key);
    if (id === undefined) { id = ids.size; ids.set(key, id); flat.push(...v); }
    list.push(id);
  }
  const out = new THREE.BufferGeometry(), n = ids.size;
  names.forEach((name, k) => { const s = sizes[k]!, a = new Float32Array(n * s); for (let v = 0; v < n; v++) for (let c = 0; c < s; c++) a[v * s + c] = flat[v * wide + start[k]! + c]!; out.setAttribute(name, new THREE.BufferAttribute(a, s)); });
  out.setIndex(list);
  return out;
}

const box = (s: PropShape): THREE.Vector3 => { if (!('box' in s) || !s.box) throw new Error('a carton is made of flat boards'); return new THREE.Vector3(...s.box); };
const extent = (shapes: readonly PropShape[]): [number, number, number] => { const b = box(shapes[0]!), w = shapes[1]!; return [2 * b.x, (w.pos?.[1] ?? 0) + box(w).y, 2 * b.z]; };

/** Shapes the open cardboard box as the simulation has crushed and bent it: `folds` in the frame, `sim/src/carton.rs`. */
export class Carton {
  private readonly parts: Part[] = [];
  private readonly panels: Panel[];
  private readonly size: [number, number, number];
  private last = '';

  /** `shapes`: the bottom, four walls, four flaps. */
  constructor(readonly mesh: string, shapes: readonly PropShape[]) {
    this.size = extent(shapes);
    this.panels = shapes.map((s, i) => {
      const half = box(s), pos = new THREE.Vector3(...(s.pos ?? [0, 0, 0])), turn = new THREE.Quaternion(...(s.quat ?? [0, 0, 0, 1]));
      const flat = AXES.reduce((m, a) => (half.getComponent(a) < half.getComponent(m) ? a : m), 0 as 0 | 1 | 2);
      if (i < 5) return { pos, turn, half, flat, flap: null };
      const up = new THREE.Vector3(0, 1, 0).applyQuaternion(turn), hinge = pos.clone().addScaledVector(up, -half.y - 0.0005);
      const out = flat === 0 ? new THREE.Vector3(Math.sign(hinge.x), 0, 0) : new THREE.Vector3(0, 0, Math.sign(hinge.z));
      return { pos, turn, half, flat, flap: { crease: hinge, axis: new THREE.Vector3(0, 1, 0).cross(out), up, lean: Math.atan2(up.dot(out), up.y), at: 4 + i - 5 } };
    });
  }

  add(geometry: THREE.BufferGeometry): void {
    const at = geometry.getAttribute('position'), n = at.count, rest = new Float32Array(n * 3), panel = new Uint8Array(n), label = new Uint8Array(n), normal = geometry.getAttribute('normal');
    const normals = new Float32Array(n * 3);
    for (let v = 0; v < n; v++) {
      let best = Infinity;
      this.panels.forEach((b, i) => {
        p.fromBufferAttribute(at, v).sub(b.pos).applyQuaternion(q.copy(b.turn).invert());
        const out = Math.max(Math.abs(p.x) - b.half.x, Math.abs(p.y) - b.half.y, Math.abs(p.z) - b.half.z, 0);
        if (out < best - 1e-6) { best = out; panel[v] = i; }
      });
      label[v] = +(best > 2e-5);
      for (const c of AXES) { rest[v * 3 + c] = at.getComponent(v, c); if (normal) normals[v * 3 + c] = normal.getComponent(v, c); }
    }
    this.parts.push({ geometry, rest, normals, panel, label });
  }

  update(folds: Float32Array | undefined, meshes: readonly string[]): void {
    let row: Float32Array | null = null;
    for (let i = 0; folds && i < folds.length; i += ROW) if (meshes[folds[i]!] === this.mesh) row = folds.subarray(i, i + ROW);
    const now = row ? Array.from(row, (x) => x.toFixed(4)).join() : '';
    if (now === this.last) return;
    this.last = now;
    for (const part of this.parts) {
      const at = part.geometry.getAttribute('position') as THREE.BufferAttribute, normal = part.geometry.getAttribute('normal') as THREE.BufferAttribute | undefined;
      if (!row) { (at.array as Float32Array).set(part.rest); (normal?.array as Float32Array | undefined)?.set(part.normals); } else {
        for (let v = 0; v < at.count; v++) { this.bend(p.fromArray(part.rest, v * 3), this.panels[part.panel[v]!]!, part.panel[v]!, row, part.label[v]!); at.setXYZ(v, p.x, p.y, p.z); }
        if (normal) part.geometry.computeVertexNormals();
      }
      at.needsUpdate = true; if (normal) normal.needsUpdate = true;
    }
  }

  /** How far the creases that run across `a` stand out of line. */
  private wide(a: 0 | 1 | 2, left: readonly [number, number, number]): number { return Math.min(BUCKLE, this.size[a] * 0.25 * Math.sqrt(Math.max(0, 1 - left[a] ** 2))); }

  /** Where a point of panel `i` has gone. */
  private bend(x: THREE.Vector3, b: Panel, i: number, row: Float32Array, label: number): void {
    const left = [row[1]!, row[2]!, row[3]!] as const, size = this.size, down = 1 - left[1];
    /** The rim comes down unevenly, by the same amount for a wall and the flap on it. */
    const dip = (side: number, u: number): number => down * size[1] * 0.10 * (0.5 + 0.5 * Math.sin(4.3 * u + side * 2.1)) * (1 - u * u);
    if (b.flap) {
      const f = b.flap, along = b.flat === 0 ? 2 : 0, u = x.getComponent(along) / (size[along]! * 0.5);
      const far = x.sub(f.crease).dot(f.up), now = f.lean + row[f.at]!;
      x.applyAxisAngle(f.axis, row[f.at]!);
      // Folded down over a wall that bulges it lies on the bulge, not in it.
      const low = -Math.cos(now) * far, bulge = 0.003 * Math.min(1, 6 * (1 - Math.min(...left))) + this.wide(1, left) + this.wide(along, left);
      if (low > 0) x.setComponent(b.flat, x.getComponent(b.flat) + Math.sign(f.crease.getComponent(b.flat)) * Math.max(0, bulge * Math.min(1, low / 0.012) - Math.sin(now) * far));
      x.setComponent(along, x.getComponent(along) * left[along]!);
      for (const c of AXES) x.setComponent(c, x.getComponent(c) + f.crease.getComponent(c) * (c === along ? 1 : left[c]!));
      x.y -= dip(i - 4, u);
      return;
    }
    const rest = [x.x, x.y, x.z] as const, n = b.flat, home = b.pos.getComponent(n);
    const span = (a: number): number => rest[a]! / size[a]! + (a === 1 ? 0 : 0.5);
    // The label is cut into other triangles than the board under it, so where that is creased it needs a little air.
    let out = label * 0.0014 * Math.min(1, 6 * (1 - Math.min(...left)));
    for (const a of AXES) {
      if (a === n) continue;
      const other = 3 - a - n, u = Math.min(1, Math.abs(span(other) * 2 - 1)), t = Math.min(1, Math.max(0, span(a)));
      out += this.wide(a, left) * crease(t + 0.10 * Math.sin(3.7 * u + 1.9 * i) * 4 * t * (1 - t)) * (1 - u ** 4);
    }
    for (const a of AXES) x.setComponent(a, a === n ? home * left[a]! + rest[a]! - home : rest[a]! * left[a]!);
    x.setComponent(n, x.getComponent(n) + (i === 0 ? Math.abs(out) * 0.4 : out * Math.sign(home)));
    if (i > 0) x.y -= dip(i, span(n === 0 ? 2 : 0) * 2 - 1) * Math.min(1, Math.max(0, span(1)));
  }
}
