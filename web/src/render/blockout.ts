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

/** What a level slice through the walls shows: one flat rectangle per solid, which the shader lifts to the height of the cut. */
export function roomCaps(room: RoomSpec): { geometry: THREE.BufferGeometry; material: string; cut: CutGroup }[] {
  const groups = new Map<string, { material: string; cut: CutGroup; position: number[]; span: number[] }>();
  for (const s of room.solids) {
    if (s.shape !== 'box' || !s.cut || s.cut === 'ceiling' || s.cut === 'partition') continue;
    const [w, h, d] = s.size!, [x, y, z] = s.pos ?? [0, 0, 0], key = `${s.cut}|${s.mat}`;
    let g = groups.get(key);
    if (!g) groups.set(key, (g = { material: s.mat, cut: s.cut, position: [], span: [] }));
    for (const [i, k] of [[-1, -1], [-1, 1], [1, 1], [-1, -1], [1, 1], [1, -1]] as const) { g.position.push(x + (i * w) / 2, 0, z + (k * d) / 2); g.span.push(y - h / 2, y + h / 2); }
  }
  return [...groups.values()].map(({ material, cut, position, span }) => {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.Float32BufferAttribute(position, 3));
    geometry.setAttribute('normal', new THREE.Float32BufferAttribute(position.map((_, i) => (i % 3 === 1 ? 1 : 0)), 3));
    geometry.setAttribute('aSpan', new THREE.Float32BufferAttribute(span, 2));
    return { geometry, material, cut };
  });
}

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
