import * as THREE from 'three';
import type { Batch } from './surfaces';

/**
 * What the drawn surface is like at one point: how far it stands off the hit's plane, its normal, and everything its
 * texture hangs on. `far` is the light of the face round the corner and its share, when a scar runs over an edge.
 */
export interface Spot { z: number; n: [number, number, number]; uv: [number, number]; uv1: [number, number]; far: [number, number, number]; tint: [number, number, number, number] }

type Weights = [number, number, number];
const BINS = 12;
/** How far behind the simulation's plain solid the thing drawn may lie, m, and how far in front of it. Loose cloth hangs well clear of its box, and only its own draws are asked. */
const DEEP = 0.07, FRONT = 0.03, LOOSE = 0.08;
const boxes = new WeakMap<THREE.BufferGeometry, THREE.Box3>();
const I = new THREE.Matrix4();

/**
 * The part of a drawn mesh round a hit, in the hit's own frame. The simulation hits plain solids; what is drawn there
 * may bulge, bend, end in a bevel or lie a finger's width further out, and a scar has to follow it.
 */
export class Skin {
  private readonly bins: number[][] = Array.from({ length: BINS * BINS }, () => []);
  /** Corners in the frame, nine numbers a triangle, and the vertices they come from. */
  private readonly corners: number[] = [];
  private readonly verts: number[] = [];
  private readonly flat = new THREE.Matrix3();
  readonly batch: Batch;

  private constructor(batch: Batch, private readonly reach: number) { this.batch = batch; }

  static find(hosts: readonly Batch[], frame: ArrayLike<number>, reach: number, mat: number): Skin | null {
    const o = new THREE.Vector3(frame[0], frame[1], frame[2]), into = new THREE.Matrix4().makeBasis(vec(frame, 3), vec(frame, 6), vec(frame, 9)).setPosition(o).invert();
    const size = reach + 0.004, near = new THREE.Sphere(o, Math.hypot(size, size, LOOSE));
    let best: Skin | null = null, least = Infinity;
    for (const b of hosts) {
      const g = b.mesh.geometry, world = b.placement.kind === 'static' ? b.mesh.matrixWorld : I;
      let box = boxes.get(g);
      if (!box) { g.computeBoundingBox(); boxes.set(g, (box = g.boundingBox!.clone())); }
      if (!box.clone().applyMatrix4(world).intersectsSphere(near)) continue;
      const front = b.placement.kind === 'static' ? FRONT : LOOSE;
      const m = into.clone().multiply(world), e = m.elements, pos = g.getAttribute('position'), ix = g.index, last = Math.min(ix ? ix.count : pos.count, g.drawRange.start + g.drawRange.count);
      const skin = new Skin(b, size); skin.flat.setFromMatrix4(m);
      let score = Infinity;
      const X = [0, 0, 0], Y = [0, 0, 0], Z = [0, 0, 0], V = [0, 0, 0];
      for (let i = g.drawRange.start; i + 2 < last; i += 3) {
        for (let k = 0; k < 3; k++) {
          const v = (V[k] = ix ? ix.getX(i + k) : i + k), x = pos.getX(v), y = pos.getY(v), z = pos.getZ(v);
          X[k] = e[0]! * x + e[4]! * y + e[8]! * z + e[12]!; Y[k] = e[1]! * x + e[5]! * y + e[9]! * z + e[13]!; Z[k] = e[2]! * x + e[6]! * y + e[10]! * z + e[14]!;
        }
        const [x0, x1, x2] = X as [number, number, number], [y0, y1, y2] = Y as [number, number, number], [z0, z1, z2] = Z as [number, number, number];
        if (Math.max(x0, x1, x2) < -size || Math.min(x0, x1, x2) > size || Math.max(y0, y1, y2) < -size || Math.min(y0, y1, y2) > size) continue;
        if (Math.max(z0, z1, z2) < -DEEP || Math.min(z0, z1, z2) > front) continue;
        const nz = (x1 - x0) * (y2 - y0) - (x2 - x0) * (y1 - y0), long = Math.hypot((y1 - y0) * (z2 - z0) - (y2 - y0) * (z1 - z0), (z1 - z0) * (x2 - x0) - (z2 - z0) * (x1 - x0), nz);
        if (!(nz > 0.2 * long)) continue;
        const z = skin.keep(X, Y, Z, V);
        // Another material a hair in front is a sheet that hides what was hit: the wool in a door is not painted steel.
        const other = b.surface.mat !== mat, hides = other && b.placement.kind === 'static' && z !== null && z > 4e-4;
        // A label or a line of paint on the thing itself lies on top, and is what the eye sees.
        if (z !== null && !hides) score = Math.min(score, (z > 0 && z < 0.003 ? -z : Math.abs(z)) + (z > front - 0.005 ? 1 : 0) + (other ? 0.004 : 0));
      }
      if (score < least && score < DEEP) { least = score; best = skin; }
    }
    return best;
  }

  /**
   * The hit moved to the nearest place of the thing as it is drawn, no further than `most` from it. A bag tied at the neck
   * is a stack of boxes to the simulation, and the drawn neck passes well below the top of the last one.
   */
  static nearest(hosts: readonly Batch[], frame: ArrayLike<number>, most: number): Float32Array | null {
    const o = vec(frame, 0), w = vec(frame, 9), t = new THREE.Triangle(), n = new THREE.Vector3(), p = new THREE.Vector3(), at = new THREE.Vector3(), out = new THREE.Vector3(), near = new THREE.Sphere(o, most);
    let least = most;
    for (const b of hosts) {
      const g = b.mesh.geometry, pos = g.getAttribute('position'), ix = g.index, last = Math.min(ix ? ix.count : pos.count, g.drawRange.start + g.drawRange.count);
      if (!boxes.has(g)) { g.computeBoundingBox(); boxes.set(g, g.boundingBox!.clone()); }
      if (b.placement.kind === 'static' || !boxes.get(g)!.intersectsSphere(near)) continue;
      for (let i = g.drawRange.start; i + 2 < last; i += 3) {
        t.a.fromBufferAttribute(pos, ix ? ix.getX(i) : i); t.b.fromBufferAttribute(pos, ix ? ix.getX(i + 1) : i + 1); t.c.fromBufferAttribute(pos, ix ? ix.getX(i + 2) : i + 2);
        const far = t.closestPointToPoint(o, p).distanceTo(o);
        if (far < least && t.getNormal(n).dot(w) > 0.1) { least = far; at.copy(p); out.copy(n); }
      }
    }
    if (least === most) return null;
    const u = vec(frame, 3).addScaledVector(out, -vec(frame, 3).dot(out)).normalize(), v = new THREE.Vector3().crossVectors(out, u);
    return new Float32Array([...at, ...u, ...v, ...out]);
  }

  /** Files a triangle and returns how high it stands over the middle, when it covers it. */
  private keep(X: number[], Y: number[], Z: number[], V: number[]): number | null {
    const id = this.verts.length / 3, bin = (v: number) => Math.min(BINS - 1, Math.max(0, Math.floor((v / this.reach + 1) * 0.5 * BINS)));
    this.corners.push(X[0]!, Y[0]!, Z[0]!, X[1]!, Y[1]!, Z[1]!, X[2]!, Y[2]!, Z[2]!); this.verts.push(V[0]!, V[1]!, V[2]!);
    for (let y = bin(Math.min(...Y)); y <= bin(Math.max(...Y)); y++) for (let x = bin(Math.min(...X)); x <= bin(Math.max(...X)); x++) this.bins[x + y * BINS]!.push(id);
    const w = this.weights(id, 0, 0);
    return Math.min(...w) >= -1e-6 ? w[0] * Z[0]! + w[1] * Z[1]! + w[2] * Z[2]! : null;
  }

  private weights(t: number, x: number, y: number): Weights {
    const c = this.corners, o = t * 9, ax = c[o]!, ay = c[o + 1]!, bx = c[o + 3]!, by = c[o + 4]!, cx = c[o + 6]!, cy = c[o + 7]!;
    const det = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay), v = ((x - ax) * (cy - ay) - (cx - ax) * (y - ay)) / det, w = ((bx - ax) * (y - ay) - (x - ax) * (by - ay)) / det;
    return [1 - v - w, v, w];
  }

  /**
   * Picks the patch of baked light that covers most of these points (u, v pairs). A break across an edge of the room is
   * a surface of its own: lit half from one patch and half from another it would show a seam where the edge used to be.
   * So it takes that patch all over, and fades to the other where it runs round the corner.
   */
  settle(rim: ArrayLike<number>): void {
    const a = this.batch.mesh.geometry.getAttribute('uv1'), n = this.verts.length / 3;
    if (!a || n < 2) return;
    const root = Int32Array.from({ length: n }, (_, i) => i), top = (i: number) => { while (root[i] !== i) i = root[i] = root[root[i]!]!; return i; }, first = new Map<string, number>();
    this.verts.forEach((v, i) => { const t = Math.floor(i / 3), key = `${a.getX(v).toFixed(5)} ${a.getY(v).toFixed(5)}`, o = first.get(key); if (o === undefined) first.set(key, t); else root[top(t)] = top(o); });
    const votes = new Map<number, number>();
    for (let i = 0; i < rim.length; i += 2) { const c = top(this.locate(rim[i]!, rim[i + 1]!).tri); votes.set(c, (votes.get(c) ?? 0) + 1); }
    if (votes.size < 2) return;
    const main = [...votes].reduce((x, y) => (y[1] > x[1] ? y : x))[0];
    this.lit = root.map((_, i) => (top(i) === main ? 1 : 0)); this.unlit = this.lit.map((v) => 1 - v);
  }
  private lit: Int32Array | null = null;
  private unlit: Int32Array | null = null;

  /** The topmost triangle over a point, or else the nearest: its weights there, and the same held inside it. */
  private locate(x: number, y: number, only: Int32Array | null = null): { tri: number; w: Weights; held: Weights; off: number } {
    const c = this.corners, bin = (v: number) => Math.min(BINS - 1, Math.max(0, Math.floor((v / this.reach + 1) * 0.5 * BINS)));
    let tri = -1, w: Weights = [1, 0, 0], high = -Infinity;
    for (const t of this.bins[bin(x) + bin(y) * BINS]!) {
      if (only && !only[t]) continue;
      const k = this.weights(t, x, y);
      if (Math.min(k[0], k[1], k[2]) < -1e-5) continue;
      const z = k[0] * c[t * 9 + 2]! + k[1] * c[t * 9 + 5]! + k[2] * c[t * 9 + 8]!;
      if (z > high) { high = z; tri = t; w = k; }
    }
    if (tri >= 0) return { tri, w, held: w, off: 0 };
    let off = Infinity, held = w;
    for (let t = 0; t < this.verts.length / 3; t++) {
      if (only && !only[t]) continue;
      const k = this.weights(t, x, y), h = k.map((v) => Math.max(v, 0)) as Weights, s = h[0] + h[1] + h[2]; h[0] /= s; h[1] /= s; h[2] /= s;
      const d = Math.hypot(h[0] * c[t * 9]! + h[1] * c[t * 9 + 3]! + h[2] * c[t * 9 + 6]! - x, h[0] * c[t * 9 + 1]! + h[1] * c[t * 9 + 4]! + h[2] * c[t * 9 + 7]! - y);
      if (d < off) { off = d; tri = t; w = k; held = h; }
    }
    return { tri, w, held, off };
  }

  /** The surface at a point of the hit's plane. Past its last triangle the texture runs on and the light stays that of the edge. */
  at(x: number, y: number): Spot {
    const c = this.corners, { tri, w, held } = this.locate(x, y), lamp = this.lit ? this.locate(x, y, this.lit) : { tri, held, off: 0 }, other = this.unlit && this.locate(x, y, this.unlit);
    const g = this.batch.mesh.geometry, corner = (t: number) => [this.verts[t * 3]!, this.verts[t * 3 + 1]!, this.verts[t * 3 + 2]!] as const;
    const mix = (name: string, size: number, by: Weights, V = corner(tri)): number[] => {
      const a = g.getAttribute(name); if (!a) return new Array<number>(size).fill(name === 'color' ? 1 : 0);
      return Array.from({ length: size }, (_, i) => (i < a.itemSize ? by[0] * a.getComponent(V[0], i) + by[1] * a.getComponent(V[1], i) + by[2] * a.getComponent(V[2], i) : 1));
    };
    const n = new THREE.Vector3(...(mix('normal', 3, held) as [number, number, number])).applyMatrix3(this.flat).normalize();
    if (n.z < 0.2) n.set(0, 0, 1);
    return {
      z: held[0] * c[tri * 9 + 2]! + held[1] * c[tri * 9 + 5]! + held[2] * c[tri * 9 + 8]!, n: [n.x, n.y, n.z],
      far: other ? [...(mix('uv1', 2, other.held, corner(other.tri)) as [number, number]), fade(lamp.off - other.off)] : [0, 0, 0],
      uv: mix('uv', 2, w) as Spot['uv'], uv1: mix('uv1', 2, lamp.held, corner(lamp.tri)) as Spot['uv1'], tint: mix('color', 4, held) as Spot['tint'],
    };
  }
}

/** Share of the other face's light, this far past the edge, m. */
const fade = (past: number) => { const t = Math.min(Math.max(past / 0.02 + 0.5, 0), 1); return t * t * (3 - 2 * t); };
const vec = (a: ArrayLike<number>, i: number) => new THREE.Vector3(a[i], a[i + 1], a[i + 2]);
