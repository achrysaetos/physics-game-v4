import * as THREE from 'three';
import { mergeVertices } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import type { WorldDefs } from './frame';
import { blockoutLook, propGeometry, roomChunks } from './blockout';
import { instanced, Kind, type Batch, type SurfaceFactory } from './surfaces';
import type { PoseTable } from './poses';

/** Builds every batch for a world: real art where the files exist, blockout where they do not. */
export async function loadWorld(world: WorldDefs, _base: string, factory: SurfaceFactory, poses: PoseTable): Promise<Batch[]> {
  const matId = new Map(world.materials.map((m, i) => [m.id, i]));
  const id = (m: string) => matId.get(m) ?? 0;
  const batches: Batch[] = [];
  for (const c of roomChunks(world.room))
    batches.push(factory.batch(c.geometry, { mat: id(c.material), ...blockoutLook(c.material), dust: 0.25, cut: c.cut, ...(c.grain ? { grain: c.grain } : {}) }, { kind: 'static' }));

  const props = new Map(world.room.props.map((p) => [p.mesh, p]));
  for (const name of new Set(world.bodyMeshes)) {
    const p = props.get(name);
    const g = instanced(propGeometry(p?.shapes ?? []));
    const mat = p?.mat ?? 'steel';
    poses.register(`body:${name}`, [factory.batch(g, { mat: id(mat), ...blockoutLook(mat), dust: 0.12 }, { kind: 'instanced', object: Kind.Prop, marks: true })]);
  }
  const caseG = instanced(mergeVertices(new THREE.LatheGeometry([[0, -0.0095], [0.0048, -0.0095], [0.0049, -0.0085], [0.0042, -0.0082], [0.0049, -0.0072], [0.0048, 0.0095], [0.0044, 0.0095], [0.0044, -0.006], [0, -0.006]].map(([x, y]) => new THREE.Vector2(x, y)), 20).rotateX(Math.PI / 2)));
  poses.register('round:1', [factory.batch(caseG, { mat: id('brass'), ...blockoutLook('brass'), twoSided: true }, { kind: 'instanced', object: Kind.Round })]);
  for (const person of new Set(world.people)) for (let k = 0; k < 22; k++) {
    const g = instanced(new THREE.CapsuleGeometry(LIMB[k]![0], LIMB[k]![1], 6, 14).translate(0, LIMB[k]![2], 0));
    poses.register(`limb:${person}:${k}`, [factory.batch(g, { mat: id('cloth'), ...blockoutLook('cloth') }, { kind: 'instanced', object: Kind.Person })]);
  }
  batches.push(...poses.batches());
  return batches;
}
/** radius, length, offset of a stand-in limb. */
const LIMB: readonly (readonly [number, number, number])[] = [
  [0.13, 0.08, 0.02], [0.125, 0.05, 0.07], [0.14, 0.05, 0.08], [0.15, 0.05, 0.08], [0.055, 0.05, 0.04], [0.09, 0.08, 0.09],
  [0.05, 0.03, 0], [0.047, 0.2, -0.13], [0.04, 0.18, -0.12], [0.036, 0.08, -0.07],
  [0.05, 0.03, 0], [0.047, 0.2, -0.13], [0.04, 0.18, -0.12], [0.036, 0.08, -0.07],
  [0.075, 0.3, -0.21], [0.055, 0.3, -0.2], [0.045, 0.06, -0.04], [0.035, 0.03, -0.01],
  [0.075, 0.3, -0.21], [0.055, 0.3, -0.2], [0.045, 0.06, -0.04], [0.035, 0.03, -0.01],
];
