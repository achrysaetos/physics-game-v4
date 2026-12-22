import * as THREE from 'three';
import { MeshoptSimplifier as simplifier, type Flags } from 'meshoptimizer';

/** A run of the index buffer that draws the mesh with fewer triangles, and how far it strays from the full shape, in metres. */
export interface Level { start: number; count: number; error: number }

/** A turned normal weighs as much as a point that moved this many metres; on small things, this share of their radius. The same for vertex colour at half the rate. */
const NORMAL = 0.04, SHARE = 0.25;
const LEAST = 60, STEPS = 9;

export const levelsOf = (g: THREE.BufferGeometry): readonly Level[] | undefined => g.userData.levels as Level[] | undefined;

/** Must be awaited before the first `coarsen`. */
export const ready = simplifier.ready;

/**
 * Adds coarser versions of a mesh behind its own index. They use the same vertices, so skinning, folds and baked light still fit.
 * `care` multiplies the weight of a turned normal: machined flats show a normal that leans a few degrees as a crease.
 */
export function coarsen(g: THREE.BufferGeometry, care = 1): THREE.BufferGeometry {
  if (!g.index || levelsOf(g) || g.index.count < 900) return g;
  const n = g.getAttribute('position').count, full = Uint32Array.from(g.index.array), P = floats(g, 'position', 3);
  g.computeBoundingSphere();
  const radius = g.boundingSphere!.radius, most = Math.min(0.05, radius * 0.2), turn = care * Math.min(NORMAL, radius * SHARE);
  const parts: [Float32Array, number, number][] = [[floats(g, 'normal', 3), 3, turn]];
  if (g.hasAttribute('uv')) { const uv = floats(g, 'uv', 2); parts.push([uv, 2, spread(full, P, uv)]); }
  if (g.hasAttribute('color')) parts.push([floats(g, 'color', 3), 3, turn / 2]);
  const stride = parts.reduce((s, p) => s + p[1], 0), attributes = new Float32Array(n * stride), weights: number[] = [];
  let at = 0;
  for (const [a, size, weight] of parts) {
    for (let v = 0; v < n; v++) for (let k = 0; k < size; k++) attributes[v * stride + at + k] = a[v * size + k]!;
    for (let k = 0; k < size; k++) weights.push(weight);
    at += size;
  }
  const loose = weights.map((w, k) => (g.hasAttribute('uv') && (k === 3 || k === 4) ? w * 0.05 : w));
  const lists: Uint32Array[] = [full], levels: Level[] = [{ start: 0, count: full.length, error: 0 }];
  let last: Uint32Array = full, error = 0, end = full.length;
  for (let i = 0; i < STEPS && last.length > LEAST * 3; i++) {
    const less = (flags: Flags[], w = weights) => simplifier.simplifyWithAttributes(last, P, 3, attributes, stride, w, null, Math.floor(last.length / 6) * 3, most, ['ErrorAbsolute', 'Prune', ...flags]);
    let [index, more] = less([]);
    // Hard edges and texture seams hold a small part together too well; past that point they may close.
    if (!index.length || index.length > last.length * 0.7) [index, more] = less(['Permissive'], loose);
    if (index.length > last.length * 0.85 || !index.length) break;
    error += more; last = index; lists.push(index);
    levels.push({ start: end, count: index.length, error }); end += index.length;
  }
  const all = n > 65535 ? new Uint32Array(end) : new Uint16Array(end);
  lists.forEach((l, i) => all.set(l, levels[i]!.start));
  g.setIndex(new THREE.BufferAttribute(all, 1)); g.setDrawRange(0, full.length);
  g.userData.levels = levels;
  return g;
}

/** Several meshes as one that only casts shadows, each no finer than `reach` metres asks for. */
export function silhouette(parts: readonly { geometry: THREE.BufferGeometry; matrix?: THREE.Matrix4 }[], reach: number): THREE.BufferGeometry {
  const position: number[] = [], normal: number[] = [], index: number[] = [], p = new THREE.Vector3(), n = new THREE.Vector3(), turn = new THREE.Matrix3();
  for (const { geometry: g, matrix } of parts) {
    const P = g.getAttribute('position'), N = g.getAttribute('normal'), levels = levelsOf(g), { start, count } = levels ? pickLevel(levels, reach) : { start: 0, count: g.index?.count ?? P.count };
    const seen = new Map<number, number>(); if (matrix) turn.getNormalMatrix(matrix);
    for (let i = start; i < start + count; i++) {
      const v = g.index ? g.index.getX(i) : i;
      let k = seen.get(v);
      if (k === undefined) {
        seen.set(v, (k = position.length / 3));
        p.fromBufferAttribute(P, v); n.fromBufferAttribute(N, v); if (matrix) { p.applyMatrix4(matrix); n.applyMatrix3(turn).normalize(); }
        position.push(p.x, p.y, p.z); normal.push(n.x, n.y, n.z);
      }
      index.push(k);
    }
  }
  const out = new THREE.BufferGeometry();
  out.setAttribute('position', new THREE.Float32BufferAttribute(position, 3)); out.setAttribute('normal', new THREE.Float32BufferAttribute(normal, 3)); out.setIndex(index);
  return out;
}

/** The coarsest level that strays less than `reach` metres. Below `enough` triangles more of them would be lost between the pixels, however far it strays. */
export function pickLevel(levels: readonly Level[], reach: number, enough = Infinity): Level {
  let best = levels[0]!;
  for (const l of levels) if (l.error <= reach || best.count > enough * 3) best = l;
  return best;
}

function floats(g: THREE.BufferGeometry, name: string, size: number): Float32Array {
  const a = g.getAttribute(name), out = new Float32Array(a.count * size);
  for (let v = 0; v < a.count; v++) for (let k = 0; k < size; k++) out[v * size + k] = a.getComponent(v, k);
  return out;
}

/** Metres that one unit of texture coordinate covers. */
function spread(index: Uint32Array, P: Float32Array, uv: Float32Array): number {
  const a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3();
  let solid = 0, flat = 0;
  for (let i = 0; i < index.length; i += 3) {
    const [x, y, z] = [index[i]!, index[i + 1]!, index[i + 2]!];
    a.fromArray(P, x * 3); b.fromArray(P, y * 3).sub(a); c.fromArray(P, z * 3).sub(a); solid += b.cross(c).length();
    flat += Math.abs((uv[y * 2]! - uv[x * 2]!) * (uv[z * 2 + 1]! - uv[x * 2 + 1]!) - (uv[z * 2]! - uv[x * 2]!) * (uv[y * 2 + 1]! - uv[x * 2 + 1]!));
  }
  return flat > 0 ? Math.sqrt(solid / flat) : 0;
}
