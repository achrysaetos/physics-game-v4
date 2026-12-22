import * as THREE from 'three';
import { GRAIN, MARK, SEGMENTS, type CameraState, type FrameInput, type OverlayItems, type RoomSpec, type ScarView, type ShardDef, type WorldDefs } from './frame';
import type { PersonSpec } from './people';
import type { Batch } from './surfaces';

const QUAD = new Float32Array([-0.01, -0.01, 0.01, -0.01, 0.01, 0.01, -0.01, 0.01]);
const UP = new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]);
const square = (z: number) => new Float32Array([-0.01, -0.01, z, 0.01, -0.01, z, 0.01, 0.01, z, -0.01, 0.01, z]);

/** A scar the size of a fingernail on some face of a mesh, to try the look that mesh gives its scars. */
function scarOn(b: Batch, body: number, material: number): ScarView | null {
  const g = b.mesh.geometry, pos = g.getAttribute('position'), ix = g.index, m = body < 0 ? b.mesh.matrixWorld : new THREE.Matrix4();
  const at = (i: number) => new THREE.Vector3().fromBufferAttribute(pos, ix ? ix.getX(i) : i).applyMatrix4(m);
  const count = ix ? ix.count : pos.count;
  for (let i = 0; i + 2 < Math.min(count, 600); i += 3) {
    const [a, c, d] = [at(i), at(i + 1), at(i + 2)], u = c.clone().sub(a), n = u.clone().cross(d.clone().sub(a));
    if (n.length() < 1e-7) continue;
    n.normalize(); u.normalize();
    const o = a.clone().add(c).add(d).divideScalar(3), v = n.clone().cross(u);
    const frame = new Float32Array([...o, ...u, ...v, ...n]);
    return { material, body, frame, through: false, cuts: [{ frame, deep: 0, outline: QUAD }], core: { seed: 1, radius: 0.01, pit: 0.004, lead: 1, powder: 1, ragged: 0, strata: [material, 1] }, positions: square(0.0005), normals: UP, index: [0, 1, 2, 0, 2, 3], layer: [0, 1, 2, 11] };
  }
  return null;
}

/**
 * One of everything the game can ever show, all at once, so that every shader is built and every picture is on
 * the GPU before the player sees the first frame. It plays late in world time; the real start then reads as a rewind.
 */
export function rehearsal(world: WorldDefs, specs: readonly (PersonSpec | null)[], room: readonly Batch[], bodyBatches: (body: number) => readonly Batch[]): { world: WorldDefs; frames: FrameInput[]; camera: CameraState; overlay: OverlayItems } {
  const R: RoomSpec = world.room, mat = (id: string) => Math.max(world.materials.findIndex((m) => m.id.startsWith(id)), 0), still = [0, 0, 0, 1];
  const shardDefs: ShardDef[] = [...new Set(['glass', 'plaster', 'pine'].map(mat))].map((material) => ({ material, positions: square(0), normals: UP, layer: [0, 1, 8, 11], index: [0, 1, 2, 0, 2, 3] }));
  shardDefs.push({ material: mat('glass'), raft: { outline: QUAD, centreU: 0, centreV: 0, thick: 0.01, pitch: 0.008, strikeU: 0, strikeV: 0, seed: 1 } });
  const fake: WorldDefs = { ...world, shardDefs };

  const scars: ScarView[] = [], seen = new Set<string>();
  const wound = (b: Batch, body: number) => {
    const key = Object.keys(b.gbuffer?.defines ?? {}).sort().join();
    if (seen.has(key) || b.surface.cut === 'ceiling') return;
    const s = scarOn(b, body, b.surface.mat); if (s) { seen.add(key); scars.push(s); }
  };
  room.filter((b) => b.placement.kind === 'static').forEach((b) => wound(b, -1));
  world.room.props.forEach((_, i) => bodyBatches(i).forEach((b) => wound(b, i)));
  // A chip off each of those faces.
  for (const s of scars) shardDefs.push({ material: s.material, positions: square(0), normals: UP, layer: [0, 0, 1, 1], index: s.index, from: { body: s.body, face: s.frame, lay: new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]) } });

  // And one in the air: where a bullet meets something that nobody drew, the scar wears the look of its material.
  const nowhere = new Float32Array([0, 1.7, 0, 1, 0, 0, 0, 0, -1, 0, 1, 0]);
  scars.push({ material: mat('concrete'), body: -1, frame: nowhere, through: false, cuts: [{ frame: nowhere, deep: 0, outline: QUAD }], core: { seed: 1, radius: 0.01, pit: 0.004, lead: 1, powder: 1, ragged: 0, strata: [mat('concrete'), 1] }, positions: square(0.0005), normals: UP, index: [0, 1, 2, 0, 2, 3], layer: [0, 1, 2, 11] });

  const people = specs.map((spec, i) => {
    const bones = new Float32Array(22 * 7), x = -2 + (i % 5), z = -1 + Math.floor(i / 5);
    if (spec) SEGMENTS.forEach((s, k) => { const j = spec.joints[s]; bones.set([j[0] + x, j[1], j[2] + z, ...still], k * 7); });
    return { bones, fingers: new Float32Array(10).fill(0.4), face: new Float32Array([0.5, 0.2, 0.2, 0, 0, 0]), ...(i ? {} : { wounds: new Float32Array([2, 0, 0.05, 0.1, 0.005, 30, 1, 0.5, 0, 0, 1, 0]) }) };
  });
  const row = (n: number, f: (i: number) => number[]) => new Float32Array(Array.from({ length: n }, (_, i) => f(i)).flat());
  const T = 1e7, dt = 1 / 60, muzzle = [0, 1.4, 0], base: FrameInput = {
    time: T, dt, world: fake,
    bodies: row(R.props.length, (i) => [i, ...R.props[i]!.pos, ...R.props[i]!.quat]), people,
    guns: world.guns.map((g) => row(1 + g.parts.length, () => [0, 1.4, 0.4, ...still])),
    rounds: row(12, (i) => [i, -0.5 + i * 0.05, 1.2, 0.5, ...still, 0.9]), bullets: row(6, (i) => [0.2, 1 + i * 0.1, 0.5, 1, 0, 0, [0.009, 0.0056, 0.0084][i % 3]!, i % 2]),
    shards: row(shardDefs.length, (i) => [i, 0.5, 0.8, 0.2 * i, ...still]),
    marks: row(Object.keys(MARK).length, (i) => [Object.values(MARK)[i]!, i % 2 ? 0 : -1, 0.1 * i, 0, 0.5, 0, 1, 0, 1, 0, 0, 0.02, 0.005, 0.3]), scars,
    grains: row(Object.keys(GRAIN).length, (i) => [0, 1.5, 0.1 * i, 0.03, 0.4, i, 0, 0.5]),
    light: new Float32Array([...muzzle, 1, 0, 0, 1, 2400, 0.03]), clouds: new Float32Array([...muzzle, 4e-4, 4e-4, 4e-4, 0, 0, 0, 1e-3, -1, ...muzzle, 4e-4, 4e-4, 4e-4, 0, 0, 0, 1e-3, 3]), glow: new Float32Array([...muzzle, 1e-3, 1e-4, 1e-4, 0, 0, 0, 0.1, 2300, ...muzzle, 1, 1e-9, 1e-9, 0, 0, 0, 0.1, 2300]), events: new Float32Array(0),
    air: { nx: 2, ny: 2, nz: 2, density: new Float32Array(8).fill(0.15) }, panes: row(R.panes.length, (i) => [i % 2, 0, 0, 3, 0.01, 0, 0, 0]),
  };
  const none = new Float32Array(0), after: FrameInput = { ...base, time: T + dt, light: none, clouds: none, glow: none, events: none, shards: none, scars: [], marks: none, rounds: none, bullets: none, grains: none, air: null, panes: new Float32Array(R.panes.length * 8), people: people.map((p) => ({ bones: p.bones, fingers: p.fingers, face: p.face })) };
  return {
    world: fake, frames: [base, after],
    camera: { position: [3, 6, 14], target: [0, 1, 0], fovY: 0.7, fStop: 2 },
    overlay: { points: new Float32Array([0, 1, 0, 5, 1]), lines: new Float32Array([0, 0, 0, 1, 1, 0, 1]), arrows: new Float32Array([0, 1, 0, 0, 1, 0, 2]), arcs: new Float32Array([0, 1, 0, 0, 1, 0, 0.1, 3]), polygons: [{ points: new Float32Array([0, 0, 0, 1, 0, 0, 0, 0, 1]), color: 4 }] },
  };
}
