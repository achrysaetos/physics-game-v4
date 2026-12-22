import * as THREE from 'three';
import { ConvexGeometry } from 'three/examples/jsm/geometries/ConvexGeometry.js';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import type { CutGroup, PropShape, RoomSpec } from './frame';
import type { Surface } from './surfaces';

/** Colours and finish for surfaces that have no art yet. */
const LOOK: Record<string, Omit<Surface, 'mat'>> = {
  concrete: { color: [0.36, 0.345, 0.32], rough: 0.8, procedural: true },
  brick: { color: [0.45, 0.24, 0.17], rough: 0.9, procedural: true },
  plaster: { color: [0.62, 0.59, 0.53], rough: 0.9, procedural: true },
  drywall: { color: [0.60, 0.585, 0.55], rough: 0.9, procedural: true },
  pine: { color: [0.55, 0.39, 0.23], rough: 0.7, procedural: true },
  plywood: { color: [0.55, 0.41, 0.26], rough: 0.7, procedural: true },
  steel: { color: [0.44, 0.44, 0.43], rough: 0.42, metal: 1, procedural: true },
  aluminium: { color: [0.75, 0.75, 0.76], rough: 0.35, metal: 1, procedural: true },
  tile: { color: [0.74, 0.76, 0.74], rough: 0.14 },
  brass: { color: [0.80, 0.60, 0.30], rough: 0.25, metal: 1 },
  polymer: { color: [0.05, 0.05, 0.055], rough: 0.5, procedural: true },
  cardboard: { color: [0.45, 0.33, 0.21], rough: 0.9, procedural: true },
  cloth: { color: [0.45, 0.42, 0.36], rough: 0.95, procedural: true },
  mineral_wool: { color: [0.55, 0.45, 0.22], rough: 1, procedural: true },
};
export const blockoutLook = (material: string): Omit<Surface, 'mat'> => LOOK[material] ?? { color: [0.4, 0.4, 0.4], rough: 0.7 };

function shapeGeometry(s: PropShape): THREE.BufferGeometry {
  let g: THREE.BufferGeometry;
  if ('box' in s) g = new THREE.BoxGeometry(s.box[0] * 2, s.box[1] * 2, s.box[2] * 2);
  else if ('cyl' in s) g = new THREE.CylinderGeometry(s.cyl[0], s.cyl[0], s.cyl[1] * 2, 20);
  else g = new ConvexGeometry(s.hull.map((p) => new THREE.Vector3(...p)));
  const m = new THREE.Matrix4().compose(new THREE.Vector3(...(s.pos ?? [0, 0, 0])), new THREE.Quaternion(...(s.quat ?? [0, 0, 0, 1])), new THREE.Vector3(1, 1, 1));
  return clean(g.applyMatrix4(m));
}
const clean = (g: THREE.BufferGeometry) => { const o = g.index ? g.toNonIndexed() : g; o.deleteAttribute('uv'); return o; };

export function propGeometry(shapes: readonly PropShape[]): THREE.BufferGeometry {
  return mergeGeometries(shapes.map(shapeGeometry)) ?? new THREE.BoxGeometry(0.1, 0.1, 0.1);
}

/**
 * What a level slice through the walls shows: one flat rectangle per solid, which the shader lifts to the height of the cut.
 * Where the long walls run past the end walls, the corner goes with whichever is cut, and the long wall shows its own end.
 */
export function roomCaps(room: RoomSpec): { geometry: THREE.BufferGeometry; material: string; core: string; cut: CutGroup; cutWith: CutGroup }[] {
  const groups = new Map<string, { material: string; core: string; cut: CutGroup; cutWith: CutGroup; position: number[]; normal: number[]; span: number[] }>(), end = room.size[0] / 2, side = room.size[2] / 2;
  const add = (cut: CutGroup, material: string, quad: readonly V3[], normal: V3, span: readonly [number, number], cutWith = cut, core = `core_${material}`) => {
    const key = `${cut}|${cutWith}|${material}|${core}`;
    let g = groups.get(key);
    if (!g) groups.set(key, (g = { material, core, cut, cutWith, position: [], normal: [], span: [] }));
    for (const k of [0, 1, 2, 0, 2, 3]) { g.position.push(...quad[k]!); g.normal.push(...normal); g.span.push(...span); }
  };
  for (const s of room.solids) {
    if (s.shape !== 'box' || !s.cut || s.cut === 'ceiling') continue;
    const [w, h, d] = s.size!, [x, y, z] = s.pos ?? [0, 0, 0], long = s.cut === 'north' || s.cut === 'south';
    const span = [y - h / 2, y + h / 2] as const, [x0, x1, z0, z1] = [x - w / 2, x + w / 2, z - d / 2, z + d / 2], most = long ? end : Infinity;
    // A level cut runs along the grain of a plate and across that of a post.
    const core = s.mat === 'pine' && s.grain && Math.abs(s.grain[2]) > 0.5 ? 'along_pine' : undefined;
    const flat = (cut: CutGroup, a: number, b: number) => { if (b > a) add(cut, s.mat, [[a, 0, z0], [a, 0, z1], [b, 0, z1], [b, 0, z0]], [0, 1, 0], span, s.cut!, core); };
    if (s.cut === 'partition') { flat(s.cut, x0, x1); continue; }
    flat(s.cut, Math.max(x0, -most), Math.min(x1, most));
    if (!long) {
      // The end wall's masonry reaches a plaster's thickness behind the long wall's face.
      const x = s.cut === 'west' ? x1 : x0, n = s.cut === 'west' ? 1 : -1;
      for (const [a, b] of [[z0, Math.min(z1, -side)], [Math.max(z0, side), z1]] as const) if (b > a && Math.abs(x) > end + 0.01)
        add(s.cut, s.mat, n > 0 ? [[x, 0, b], [x, 0, a], [x, 1, a], [x, 1, b]] : [[x, 0, a], [x, 0, b], [x, 1, b], [x, 1, a]], [n, 0, 0], span);
      continue;
    }
    flat('west', x0, Math.min(x1, -most)); flat('east', Math.max(x0, most), x1);
    // `y` of an upright rectangle: 0 for its foot, 1 for the height of the cut.
    if (x1 > end - 0.01) { const e = Math.min(x1, most); add(s.cut, s.mat, [[e, 0, z1], [e, 0, z0], [e, 1, z0], [e, 1, z1]], [1, 0, 0], span); }
    if (x0 < 0.01 - end) { const e = Math.max(x0, -most); add(s.cut, s.mat, [[e, 0, z0], [e, 0, z1], [e, 1, z1], [e, 1, z0]], [-1, 0, 0], span); }
  }
  return [...groups.values()].map(({ material, core, cut, cutWith, position, normal, span }) => {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.Float32BufferAttribute(position, 3));
    geometry.setAttribute('normal', new THREE.Float32BufferAttribute(normal, 3));
    geometry.setAttribute('aSpan', new THREE.Float32BufferAttribute(span, 2));
    return { geometry, material, core, cut, cutWith };
  });
}
type V3 = readonly [number, number, number];

export interface RoomChunk { geometry: THREE.BufferGeometry; material: string; cut: CutGroup | null; grain: readonly [number, number, number] | undefined }
export function roomChunks(room: RoomSpec): RoomChunk[] {
  const groups = new Map<string, { material: string; cut: CutGroup | null; grain: RoomChunk['grain']; parts: THREE.BufferGeometry[] }>();
  for (const s of room.solids) {
    const cut = s.cut ?? null, key = `${s.mat}|${cut}|${s.grain ?? ''}`;
    let g = groups.get(key);
    if (!g) groups.set(key, (g = { material: s.mat, cut, grain: s.grain, parts: [] }));
    const shape: PropShape = s.shape === 'box' && s.size
      ? { box: [s.size[0] / 2, s.size[1] / 2, s.size[2] / 2] }
      : { hull: s.points ?? [] };
    g.parts.push(shapeGeometry({ ...shape, ...(s.pos ? { pos: s.pos } : {}), ...(s.quat ? { quat: s.quat } : {}) }));
  }
  return [...groups.values()].map((g) => ({ geometry: mergeGeometries(g.parts)!, material: g.material, cut: g.cut, grain: g.grain }));
}
