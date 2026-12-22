import * as THREE from 'three';
import { mergeVertices } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import type { CutGroup, PropShape, WorldDefs } from './frame';
import { bake, classify, extra, loadBake, loadGlb, loadTexture, meshes, surfaceOf } from './art';
import { blockoutLook, propGeometry, roomCaps, roomChunks } from './blockout';
import type { BloodMesh } from './blood';
import { Carton, cutUp } from './carton';
import { coarsen, ready, silhouette } from './lod';
import { u } from './gl';
import { BONE_NAMES, hullPerson, type FoldDrive, type PersonSpec } from './people';
import { Cls, instanced, Kind, type Batch, type Ramp, type Surface, type SurfaceFactory } from './surfaces';
import type { PropCapsule } from './occluders';
import type { PoseTable, Spring } from './poses';
import { loadHang, SKIN_TILE, tiles, type Drapery, type Hang } from './soft/hang';

/** Bodies of one mesh that stood against a wall at the start: which wall, where they stood, and the plane that cuts them. */
export interface Leaning { mesh: string; wall: CutGroup; home: THREE.Vector3[]; plane: THREE.IUniform<THREE.Vector4> }

export interface Loaded {
  batches: Batch[];
  specs: (PersonSpec | null)[];
  capsules: (PropCapsule | null)[];
  /** Blend shape weights of each person, in the order `FACE`. */
  faces: THREE.IUniform<number[]>[];
  blood: Map<number, BloodMesh[]>;
  /** Clothes whose folds follow the joints. */
  folds: { person: number; drive: FoldDrive; weights: number[] }[];
  /** Corneas and tear lines: geometry and whose they are. */
  films: { geometry: THREE.BufferGeometry; person: number }[];
  /** Panes of the sights in the frame of the gun with that id. */
  lenses: Map<string, THREE.BufferGeometry>;
  leaning: Leaning[];
  cartons: Carton[];
  /** Baked irradiance probes, when there are any. */
  grid: Float32Array | null;
}
/** Rounds and cases are drawn in groups by distance, in metres, so that near ones do not make the far ones costly. */
export const ROUND_STEPS = [0, 0.7, 2, 6] as const;
/** Blend shapes this renderer drives, by the names it accepts in the GLB. */
export const FACE: readonly RegExp[] = [/lid|blink/i, /jaw|mouth_?open/i, /grimace|pain/i, /brow_knit/, /brow_raise/, /squint/, /snarl/, /mouth_stretch/];

const specFiles = import.meta.glob<PersonSpec>('../../../spec/people/*.json', { import: 'default' });
const personSpec = async (id: string): Promise<PersonSpec | null> => (await specFiles[`../../../spec/people/${id}.json`]?.()) ?? null;
const cutOf = (m: THREE.Mesh): CutGroup | null => { const v = extra(m, 'cut'); return extra(m, 'look') === 'column' ? 'column' : typeof v === 'string' && v !== 'none' ? (v as CutGroup) : null; };

/** What a slice through each material shows, and how many metres one picture of it covers in x and z. The last is true where the picture lies on its side. */
const CORES: Record<string, readonly [string, number, number, boolean?]> = {
  core_concrete: ['core_concrete', 0.6, 0.6], core_brick: ['core_brick', 0.9, 0.45], core_plaster: ['core_plaster', 0.5, 0.5], core_gypsum: ['core_gypsum', 0.25, 0.25], core_drywall: ['core_gypsum', 0.25, 0.25],
  core_endgrain: ['core_endgrain', 0.4, 0.1], core_pine: ['core_endgrain', 0.4, 0.1], along_pine: ['timber', 1.2, 2.4, true], core_plywood: ['ply_edge', 0.5, 0.072], core_mineral_wool: ['mineral_wool', 0.6, 0.6], core_steel: ['aluminium', 0.5, 0.5],
  core_aluminium: ['aluminium', 0.5, 0.5], core_tile: ['core_gypsum', 0.25, 0.25], core_polymer: ['grime', 0.4, 0.4], core_cardboard: ['cardboard', 0.5, 0.5],
};

/** What moves a spring's end, as written by the gun's exporter with node names for the parts. */
type SpringDrive = Omit<Spring, 'part' | 'on'> & { part: string; on: string };
/** Hands the squeezed shape of a spring to the vertex shader as an offset per vertex. */
function squeezable(node: THREE.Object3D): void {
  for (const m of meshes(node)) { const d = m.geometry.morphAttributes.position?.[0]; if (d) m.geometry.setAttribute('aSqueeze', d); }
}

/** Builds every batch for a world: real art where the files exist, blockout where they do not. */
export async function loadWorld(world: WorldDefs, base: string, factory: SurfaceFactory, poses: PoseTable, drapery: Drapery): Promise<Loaded> {
  const matId = new Map(world.materials.map((m, i) => [m.id, i]));
  const id = (m: unknown) => matId.get(String(m)) ?? 0;
  const batches: Batch[] = [];
  const [roomArt, light, ...propArt] = await Promise.all([loadGlb(`${base}room/room.glb`), loadBake(`${base}room/light/`), loadGlb(`${base}room/props.glb`), ...(world.areas ?? []).map((a) => loadGlb(`${a.base}props.glb`))]);
  await ready;
  const textured = (root: THREE.Object3D | null) => !!root && meshes(root).some((m) => m.geometry.hasAttribute('uv'));

  const slices = new Map(await Promise.all([...new Set(Object.values(CORES).map((c) => c[0]))].map(async (n) => [n, await loadTexture(`${base}room/tex/${n}_d.webp`, true)] as const)));
  const cut = (group: CutGroup | null, core: string): Pick<Surface, 'cut' | 'cutMap'> => {
    const c = group ? CORES[core] : undefined, map = c && slices.get(c[0]), cutMap = map && { map, metres: [c[1], c[2]] as const, turned: !!c[3] };
    return { cut: group, ...(cutMap ? { cutMap } : {}) }; };

  const details = new Map(await Promise.all([...['concrete', 'brick', 'plaster', 'paper'].map((n) => ['room', n]), ...['denim', 'flannel', 'fleece', 'canvas', 'skin'].map((n) => ['people', n])].map(async ([dir, n]) => [n!, await loadTexture(`${base}${dir}/tex/detail_${n}.webp`, false)] as const)));
  /** `extras.detail` on a material: map name, repeats across uv in u and v, strength. */
  const detail = (m: THREE.Material): Pick<Surface, 'detail'> => {
    const d = m.userData.detail as [string, number, number, number] | undefined, map = d && details.get(d[0]);
    return map ? { detail: { map, repeat: [d[1], d[2]], strength: d[3] } } : {};
  };

  if (roomArt && textured(roomArt)) {
    // The flash's shadows are drawn six ways round, so for them the room is a few large pieces.
    const pieces = new Map<string, { geometry: THREE.BufferGeometry; matrix: THREE.Matrix4 }[]>(), at = new THREE.Vector3();
    for (const m of meshes(roomArt)) {
      // A street of its own takes the place of the shop's view of one.
      const view = (m.name || m.parent?.name || '').startsWith('street__');
      if (extra(m, 'pane') || (view && world.areas?.some((a) => a.replaces.includes('pavement')))) continue;
      const material = Array.isArray(m.material) ? m.material[0]! : m.material;
      const look = surfaceOf(material, id(extra(m, 'mat')), Cls.Std);
      const b = factory.batch(coarsen(m.geometry), { ...look, ...detail(material), ...cut(cutOf(m), String(extra(m, 'core') ?? `core_${extra(m, 'mat')}`)), lightMap: light?.map ?? null, lightMapScale: 1000 }, { kind: 'static' }, { cube: !!look.alpha });
      b.mesh.matrix.copy(m.matrixWorld); b.mesh.matrixWorld.copy(m.matrixWorld);
      batches.push(b);
      if (look.alpha || view) continue;
      m.geometry.computeBoundingSphere(); at.copy(m.geometry.boundingSphere!.center).applyMatrix4(m.matrixWorld);
      const key = `${cutOf(m)}|${Math.floor(at.x / 4)}|${look.twoSided ? 2 : 1}`, list = pieces.get(key) ?? [];
      pieces.set(key, list); list.push({ geometry: m.geometry, matrix: m.matrixWorld });
    }
    for (const [key, parts] of pieces) batches.push(factory.batch(silhouette(parts, 0.003), { mat: 0, twoSided: key.endsWith('2') }, { kind: 'static' }, { seen: false, sun: false }));
  } else for (const c of roomChunks(world.room))
    batches.push(factory.batch(c.geometry, { mat: id(c.material), ...blockoutLook(c.material), dust: 0.25, ...cut(c.cut, `core_${c.material}`), ...(c.grain ? { grain: c.grain } : {}) }, { kind: 'static' }));

  for (const c of roomCaps(world.room)) {
    const b = factory.batch(c.geometry, { ...blockoutLook(c.material), procedural: false, mat: id(c.material), ...cut(c.cut, c.core), cutWith: c.cutWith }, { kind: 'static' }, { sun: false, cube: false });
    b.mesh.frustumCulled = false; batches.push(b);
  }

  const props = new Map([world.room, ...(world.areas ?? [])].flatMap((r) => r.props.map((p) => [p.mesh, p] as const)));
  const capsuleOf = new Map<string, PropCapsule | null>();
  const leaning: Leaning[] = [], [W, , D] = world.room.size, box = new THREE.Box3(), pose = new THREE.Matrix4();
  /** How much of a wall a thing can hide, in square metres. */
  const cover = (shapes: readonly PropShape[]) => shapes.reduce((sum, s) => { const h = 'box' in s && s.box ? [...s.box].sort((a, b) => b - a) : [0, 0]; return sum + 4 * h[0]! * h[1]!; }, 0);
  /** The wall that every body of this mesh leans on, if there is one: it goes with that wall. What is too slender to hide anything, such as a broom, stays. */
  const leans = (mesh: string, parts: readonly THREE.BufferGeometry[]): Leaning | null => {
    const homes = world.room.props.filter((p) => p.mesh === mesh);
    if (homes.every((p) => cover(p.shapes ?? []) < 0.5)) return null;
    const walls = homes.map((p): CutGroup | null => {
      // What stands upright by itself stays when the wall behind it goes.
      if (new THREE.Vector3(0, 1, 0).applyQuaternion(new THREE.Quaternion(...p.quat)).y > 0.999) return null;
      box.makeEmpty(); pose.compose(new THREE.Vector3(...p.pos), new THREE.Quaternion(...p.quat), new THREE.Vector3(1, 1, 1));
      for (const g of parts) { const v = g.getAttribute('position'), at = new THREE.Vector3(); for (let i = 0; i < v.count; i++) box.expandByPoint(at.fromBufferAttribute(v, i).applyMatrix4(pose)); }
      if (box.min.y > 0.05 || box.max.y < 0.6) return null;
      const gaps: [CutGroup, number][] = [['west', box.min.x + W / 2], ['east', W / 2 - box.max.x], ['north', box.min.z + D / 2], ['south', D / 2 - box.max.z]];
      return gaps.find(([, gap]) => gap < 0.08)?.[0] ?? null;
    });
    return walls[0] && walls.every((w) => w === walls[0]) ? { mesh, wall: walls[0], home: homes.map((p) => new THREE.Vector3(...p.pos)), plane: u(new THREE.Vector4(0, 1, 0, 100)) } : null;
  };
  const cartons: Carton[] = [];
  const register = (keys: string[], node: THREE.Object3D, mat: number, object: Kind, cls: (n: string) => Cls) => {
    const boards = object === Kind.Prop ? props.get(keys[0]!.slice(5)) : undefined, carton = boards?.carton && boards.shapes ? new Carton(boards.mesh, boards.shapes) : null;
    const parts = meshes(node).map((m) => { const g = bake(m, node); return [m, carton ? cutUp(g, boards!.shapes!) : coarsen(g, object === Kind.Gun ? 10 : 1)] as const; });
    const lean = object === Kind.Prop ? leans(keys[0]!.slice(5), parts.map(([, g]) => g)) : null; if (lean) leaning.push(lean);
    const looks = parts.map(([m]): Surface => { const material = Array.isArray(m.material) ? m.material[0]! : m.material; return { ...surfaceOf(material, mat, cls(material.name)), ...detail(material), ...(lean ? { cutPlane: lean.plane } : {}) }; });
    const placement = { kind: 'instanced', object, marks: object === Kind.Prop } as const;
    // Things of several materials cast one shadow.
    const solid = parts.map(([, g], i) => !looks[i]!.alpha && !g.hasAttribute('aSqueeze')), joined = solid.filter(Boolean).length > 1;
    const outline = (g: THREE.BufferGeometry) => (carton ? g : coarsen(g));
    const shade = joined ? outline(silhouette(parts.filter((_, i) => solid[i]).map(([, geometry]) => ({ geometry })), 0)) : null;
    if (carton) { for (const [, g] of parts) carton.add(g); if (shade) carton.add(shade); cartons.push(carton); }
    for (const key of keys) poses.register(key, [
      ...parts.map(([, shape], i) => factory.batch(instanced(shape), looks[i]!, placement, { sun: !joined || !solid[i], cube: !joined || !solid[i] })),
      ...(shade ? [factory.batch(instanced(shade), { mat, twoSided: looks.some((l, i) => solid[i] && l.twoSided) }, placement, { seen: false })] : []),
    ]);
  };
  for (const name of new Set(world.bodyMeshes)) {
    const p = props.get(name), mat = p?.mat ?? 'steel', node = propArt.map((a) => a?.getObjectByName(name)).find(Boolean);
    const stand = propGeometry(p?.shapes ?? []);
    capsuleOf.set(name, capsule(stand));
    if (node && textured(node)) register([`body:${name}`], node, id(mat), Kind.Prop, () => Cls.Std);
    else poses.register(`body:${name}`, [factory.batch(instanced(stand), { mat: id(mat), ...blockoutLook(mat), dust: 0.12 }, { kind: 'instanced', object: Kind.Prop, marks: true })]);
  }

  const lenses: Loaded['lenses'] = new Map();
  await Promise.all([...new Map(world.guns.map((x) => [x.id, x])).values()].map(async (g) => {
    const art = await loadGlb(`${base}guns/${g.id}.glb`), names = ['frame', ...g.parts];
    if (!art) return;
    const panes = art.getObjectByName('glass');
    if (panes) lenses.set(g.id, bake(meshes(panes)[0]!, panes));
    names.forEach((part, k) => {
      const node = art.getObjectByName(part), key = `gun:${g.id}:${k}`;
      if (!node) return;
      const spring = extra(node, 'spring') as SpringDrive | undefined;
      if (spring) { poses.springs.set(key, { ...spring, part: names.indexOf(spring.part), on: names.indexOf(spring.on) }); squeezable(node); }
      register([key], node, id('steel'), Kind.Gun, () => Cls.Std);
    });
  }));
  await Promise.all([['round9', '9mm', 'pistol'], ['round556', '556', 'carbine'], ['round12', '12ga', 'shotgun']].map(async ([file, name, gun], k) => {
    if (k && !world.guns.some((g) => g.id === gun)) return;
    const art = await loadGlb(`${base}guns/${file}.glb`);
    ['live', 'empty'].forEach((n, spent) => { const node = art?.getObjectByName(`round_${name}_${n}`); if (node) register(ROUND_STEPS.map((_, far) => `round:${2 * k + spent}@${far}`), node, id('brass'), Kind.Round, () => Cls.Std); });
    const wad = art?.getObjectByName(`round_${name}_wad`);
    if (!wad) return;
    // It flies with its base in front and its petals trailing.
    const turned = new THREE.Group().add(wad); wad.rotation.y = Math.PI; wad.position.z = 0.0195; turned.updateMatrixWorld(true);
    register([...ROUND_STEPS.map((_, far) => `round:6@${far}`), 'bullet:whole:185'], turned, id('shell'), Kind.Round, () => Cls.Std);
  }));
  if (!poses.has('round:1@0')) {
    const profile = [[0, -0.0095], [0.0048, -0.0095], [0.0049, -0.0085], [0.0042, -0.0082], [0.0049, -0.0072], [0.0048, 0.0095], [0.0044, 0.0095], [0.0044, -0.006], [0, -0.006]];
    const g = coarsen(mergeVertices(new THREE.LatheGeometry(profile.map(([x, y]) => new THREE.Vector2(x, y)), 20).rotateX(Math.PI / 2)));
    for (const far of ROUND_STEPS.keys()) poses.register(`round:1@${far}`, [factory.batch(instanced(g), { mat: id('brass'), ...blockoutLook('brass'), twoSided: true }, { kind: 'instanced', object: Kind.Round })]);
  }

  // Jacketed slugs by calibre in tenths of a millimetre, whole and mushroomed.
  for (const [cal, r, l] of [[90, 0.0045, 0.0155], [56, 0.0028, 0.021], [84, 0.0042, 0.0085]] as const) for (const spent of [false, true]) {
    const p = spent ? [[0, l * 0.42], [r * 1.5, l * 0.38], [r * 1.7, l * 0.25], [r * 1.05, l * 0.05], [r, -l * 0.25], [0, -l * 0.25]] : cal === 84 ? [[0, r], [r * 0.7, r * 0.7], [r, 0], [r * 0.7, -r * 0.7], [0, -r]]
      : [[0, l * 0.5], [r * 0.45, l * 0.45], [r * 0.8, l * 0.28], [r, l * 0.05], [r, -l * 0.5], [0, -l * 0.5]];
    const g = instanced(mergeVertices(new THREE.LatheGeometry(p.map(([x, y]) => new THREE.Vector2(x, y)), 20).rotateX(Math.PI / 2)));
    poses.register(`bullet:${spent ? 'spent' : 'whole'}:${cal}`, [factory.batch(g, { mat: id('copper'), color: [0.72, 0.42, 0.28], rough: 0.28, metal: 1, twoSided: true }, { kind: 'instanced', object: Kind.Round })]);
  }

  const specs = await Promise.all(world.people.map(personSpec));
  const art = new Map(await Promise.all([...new Set(world.people)].map(async (p) => [p, await loadGlb(`${base}people/${p}.glb`)] as const)));
  const hangs = new Map(await Promise.all([...new Set(world.people)].map(async (p) => [p, await loadHang(`${base}people/soft/${p}`)] as const)));
  const creases = await loadTexture(`${base}people/tex/crease.webp`, false);
  drapery.clear();
  const blood = new Map<number, BloodMesh[]>(), films: Loaded['films'] = [], folds: Loaded['folds'] = [];
  const faces = world.people.map(() => u([0, 0, 0, 0, 0, 0, 0, 0]));
  world.people.forEach((name, person) => {
    const root = art.get(name), spec = specs[person];
    if (root) { const list: BloodMesh[] = []; blood.set(person, list); batches.push(...skinned(root, person, factory, id, faces[person]!, list, films, folds, detail, drapery, hangs.get(name) ?? null, creases, spec?.joints ?? null)); }
    else if (spec) batches.push(factory.batch(hullPerson(spec), { mat: id('cloth'), ...blockoutLook('cloth'), cls: Cls.Cloth, sheen: 0.4 }, { kind: 'skinned', person }));
  });

  batches.push(...poses.batches());
  return { batches, specs, capsules: world.bodyMeshes.map((m) => capsuleOf.get(m) ?? null), faces, blood, films, lenses, folds, leaning, cartons, grid: light?.grid ?? null };
}

const lowest = (p: THREE.BufferAttribute | THREE.InterleavedBufferAttribute): number => { let y = Infinity; for (let v = 0; v < p.count; v++) y = Math.min(y, p.getY(v)); return y; };

/** m a soft armour vest, which only follows the bones, is drawn in front of the sweater under it, which the simulation moves. */
const VEST_OVER = 0.008;
/** m trousers are drawn farther away where a loose shirt hangs over them. Moving the shirt instead would swallow the hand that he lays on it. */
const SUNK = 0.02;
/** m the ends of trousers are drawn in front of the boots. */
const BOOT_OVER = 0.012;
const NONE: Ramp = [0, -1, 0];
/** m the skin of a forearm is drawn farther away inside of its sleeve, which lies on it. */
const SLEEVED = 0.012;

/** Where that is: from the elbow to a little before the end of the cuff. */
function sleeved(top: THREE.Mesh, joints: PersonSpec['joints']): Pick<Surface, 'over' | 'along'> {
  const [elbow, wrist] = [joints.farm_l!, joints.hand_l!].map((j) => new THREE.Vector3(...j)) as [THREE.Vector3, THREE.Vector3];
  const along = wrist.clone().sub(elbow).normalize(), p = top.geometry.getAttribute('position'), q = new THREE.Vector3();
  let end = -Infinity;
  for (let v = 0; v < p.count; v++) if (q.set(Math.abs(p.getX(v)), p.getY(v), p.getZ(v)).distanceTo(wrist) < 0.12) end = Math.max(end, q.dot(along));
  const from = elbow.dot(along);
  return { along: along.toArray(), over: [[-SLEEVED, end - 0.01, end - 0.03], [SLEEVED, from + 0.03, from]] };
}

function skinned(root: THREE.Object3D, person: number, factory: SurfaceFactory, id: (m: unknown) => number, face: THREE.IUniform<number[]>, blood: BloodMesh[], films: Loaded['films'], folds: Loaded['folds'], detail: (m: THREE.Material) => Pick<Surface, 'detail'>, drapery: Drapery, hang: Hang | null, creases: THREE.Texture | null, joints: PersonSpec['joints'] | null): Batch[] {
  const top = meshes(root).find((o) => o.name === 'top') as THREE.Mesh | undefined, shirt = hang?.sheets.find((s) => s.over > 0) && top;
  const hem = shirt && lowest(shirt.geometry.getAttribute('position'));
  return meshes(root).flatMap((o) => {
    const m = o as THREE.SkinnedMesh, material = Array.isArray(m.material) ? m.material[0]! : m.material;
    const cls = classify(`${material.name} ${m.name}`), g = m.geometry;
    if (!g.userData.remapped) {
      g.userData.remapped = true;
      const from = g.getAttribute('skinIndex'), weight = g.getAttribute('skinWeight');
      const names = m.skeleton.bones.map((b) => Math.max(BONE_NAMES.indexOf(b.name), 0));
      const idx = new Float32Array(from.count * 4), w = new Float32Array(from.count * 4);
      for (let v = 0; v < from.count; v++) for (let k = 0; k < 4; k++) {
        idx[v * 4 + k] = names[from.getComponent(v, k)] ?? 0;
        w[v * 4 + k] = weight.getComponent(v, k);
      }
      g.setAttribute('skinIndex', new THREE.BufferAttribute(idx, 4));
      g.setAttribute('skinWeight', new THREE.BufferAttribute(w, 4));
    }
    if (material.userData.clear) { films.push({ geometry: g, person }); return []; }
    const surface: Surface = { ...surfaceOf(material, id(cls === Cls.Skin ? 'skin' : 'cloth'), cls), ...detail(material) };
    if (cls !== Cls.Eye && cls !== Cls.Hair) { surface.bleeds = true; blood.push({ geometry: g, skin: cls === Cls.Skin }); }
    const sheet = hang?.sheets.find((s) => s.mesh === m.name && s.vertices === g.getAttribute('position').count);
    if (hang && sheet && creases) {
      const { over, ...place } = drapery.add(person, hang, sheet);
      surface.soft = { ...place, crease: creases, tiles: tiles(g, cls === Cls.Skin ? SKIN_TILE : undefined) };
      if (m.name === 'legs') surface.over = [hem === undefined ? NONE : [-SUNK, hem - 0.1, hem], [BOOT_OVER, 0.25, 0.15]];
      else if (cls === Cls.Cloth) surface.over = [[over, -1, 0], NONE];
    } else if (m.name === 'vest') surface.over = [[VEST_OVER, -1, 0], NONE];
    if (m.name === 'skin' && top && joints) Object.assign(surface, sleeved(top, joints));
    const drive = m.userData.drive as FoldDrive | undefined;
    if (drive) {
      const weights: number[] = new Array(16).fill(0);
      surface.folds = { ...foldTexture(g, drive.reach_m), weights: u(weights) };
      folds.push({ person, drive, weights });
      return factory.batch(coarsen(g), surface, { kind: 'skinned', person });
    }
    if (cls !== Cls.Hair) coarsen(g);
    const morph = morphs(m, face);
    if (morph) surface.morph = morph;
    return factory.batch(g, surface, { kind: 'skinned', person });
  });
}

function foldTexture(g: THREE.BufferGeometry, reach: number): { texture: THREE.DataTexture; rows: number } {
  const n = g.getAttribute('position').count, rows = Math.ceil(n / 2048), half = THREE.DataUtils.toHalfFloat;
  if (!g.userData.folds) {
    const d = new Uint16Array(2048 * rows * 16 * 4);
    ([['position', 0, reach], ['normal', 8, 2]] as const).forEach(([name, first, scale]) => g.morphAttributes[name]?.forEach((t, k) => {
      for (let v = 0; v < n; v++) { const o = ((first + k) * rows * 2048 + v) * 4; d[o] = half(t.getX(v) * scale); d[o + 1] = half(t.getY(v) * scale); d[o + 2] = half(t.getZ(v) * scale); }
    }));
    const tex = new THREE.DataTexture(d, 2048, rows * 16, THREE.RGBAFormat, THREE.HalfFloatType);
    tex.needsUpdate = true;
    g.userData.folds = tex;
  }
  return { texture: g.userData.folds as THREE.DataTexture, rows };
}

function morphs(m: THREE.SkinnedMesh, weights: THREE.IUniform<number[]>): Surface['morph'] | undefined {
  const targets = m.geometry.morphAttributes.position, names = m.morphTargetDictionary;
  if (!targets || !names) return undefined;
  const n = m.geometry.getAttribute('position').count, rows = Math.ceil(n / 2048);
  const g = m.geometry, reach = (m.userData.reach_m as number | undefined) ?? 1, normals = g.morphAttributes.normal, half = THREE.DataUtils.toHalfFloat;
  let tex = g.userData.morph as THREE.DataTexture | undefined;
  if (!tex) {
    // Offsets and how far the skin creases there, then normal offsets.
    const d = new Uint16Array(2048 * rows * 16 * 4);
    FACE.forEach((re, k) => {
      const at = Object.entries(names).find(([name]) => re.test(name))?.[1];
      if (at === undefined) return;
      const t = targets[at]!, q = normals?.[at], crease = g.getAttribute(`_crease${at >> 2}`);
      for (let v = 0; v < n; v++) {
        const o = (k * rows * 2048 + v) * 4, l = o + 8 * rows * 2048 * 4;
        d[o] = half(t.getX(v) * reach); d[o + 1] = half(t.getY(v) * reach); d[o + 2] = half(t.getZ(v) * reach); if (crease) d[o + 3] = half(crease.getComponent(v, at & 3));
        if (q) { d[l] = half(q.getX(v) * 2); d[l + 1] = half(q.getY(v) * 2); d[l + 2] = half(q.getZ(v) * 2); }
      }
    });
    for (const name of Object.keys(g.attributes)) if (name.startsWith('_crease')) g.deleteAttribute(name);
    tex = new THREE.DataTexture(d, 2048, rows * 16, THREE.RGBAFormat, THREE.HalfFloatType);
    tex.needsUpdate = true;
    g.userData.morph = tex;
  }
  return { texture: tex, rows, weights };
}

/** A capsule about as big as the thing, or null for things too small to shade the floor. */
function capsule(g: THREE.BufferGeometry): PropCapsule | null {
  g.computeBoundingBox();
  const b = g.boundingBox!, c = b.getCenter(new THREE.Vector3()), s = b.getSize(new THREE.Vector3());
  const e = [s.x, s.y, s.z] as const, order = [0, 1, 2].sort((i, j) => e[j]! - e[i]!);
  const long = e[order[0]!]!, mid = e[order[1]!]!, thin = e[order[2]!]!;
  // Open things such as tripods and saw-horses fill little of their box and cast no blob.
  if (long < 0.12 || thin < 0.03 || volume(g) < 0.28 * s.x * s.y * s.z) return null;
  const r = Math.min(Math.sqrt(mid * thin) / 2, 0.3), half = Math.max(long / 2 - r, 0.001);
  const axis = new THREE.Vector3().setComponent(order[0]!, half);
  return { a: c.clone().sub(axis), b: c.clone().add(axis), r };
}
function volume(g: THREE.BufferGeometry): number {
  const p = g.getAttribute('position'), a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3();
  let v = 0;
  for (let i = 0; i + 2 < p.count; i += 3) v += a.fromBufferAttribute(p, i).dot(b.fromBufferAttribute(p, i + 1).cross(c.fromBufferAttribute(p, i + 2))) / 6;
  return Math.abs(v);
}
