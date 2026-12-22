import * as THREE from 'three';
import { glsl, u, type Uniforms } from './gl';
import holdChunk from './glsl/hold.glsl?raw';
import marksChunk from './glsl/marks.glsl?raw';
import surfaceVs from './glsl/surface.vert.glsl?raw';
import surfaceFs from './glsl/surface.frag.glsl?raw';
import woundsChunk from './glsl/wounds.glsl?raw';
import bloodChunk from './glsl/blooddraw.glsl?raw';
import shadowFs from './glsl/shadow.frag.glsl?raw';
import blockoutChunk from './glsl/blockout.glsl?raw';
import layersChunk from './glsl/layers.glsl?raw';
import lightChunk from './glsl/light.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import clearFs from './glsl/clear.frag.glsl?raw';
import { levelsOf, type Level } from './lod';
import type { CutGroup } from './frame';
import type { TexturePress } from './press';

export const enum Cls { Std, Skin, Hair, Cloth, Eye, Coat, Aniso, Far = 8 }
export const enum Kind { Room, Prop, Person, Gun, Round, Shard, Pane }

/** Metres that a garment is drawn nearer to the eye than it is, and between which two places at rest that sets in. */
export type Ramp = readonly [number, number, number];

/** What a surface is made of, whichever file it came from. */
export interface Surface {
  mat: number;
  color?: readonly [number, number, number];
  rough?: number;
  metal?: number;
  cls?: Cls;
  coat?: number;
  sheen?: number;
  aniso?: number;
  dust?: number;
  map?: THREE.Texture | null;
  normalMap?: THREE.Texture | null;
  normalScale?: number;
  /** Occlusion, roughness, metalness in red, green, blue. */
  orm?: THREE.Texture | null;
  ormAo?: boolean;
  lightMap?: THREE.Texture | null;
  lightMapScale?: number;
  alpha?: boolean;
  twoSided?: boolean;
  procedural?: boolean;
  grain?: readonly [number, number, number];
  cut?: CutGroup | null;
  /** A second wall that takes this one down with it, for corners. */
  cutWith?: CutGroup | null;
  /** The plane of a thing that leans on a wall and goes away with it until somebody moves it. */
  cutPlane?: THREE.IUniform<THREE.Vector4>;
  /** What a slice through the solid shows, laid over the cut in metres per repeat. */
  cutMap?: { map: THREE.Texture; metres: readonly [number, number]; turned?: boolean };
  /** Close-up structure over a big map: brightness ratio / 2, normal x, normal y; repeats per unit of `uv`. */
  detail?: { map: THREE.Texture; repeat: readonly [number, number]; strength: number };
  morph?: { texture: THREE.Texture; rows: number; weights: THREE.IUniform<number[]> };
  /** Blend targets of clothes: eight weights for the left half, eight for the right; normals follow positions in the texture. */
  /** Clothes, which are worn over others or under them, and the skin inside of sleeves. Its places are heights, or lie `along` a way that both sides of the body share. */
  over?: readonly [Ramp, Ramp];
  along?: readonly [number, number, number];
  /** Its place in the textures of `Drapery`. */
  soft?: { row: number; on: THREE.IUniform<number>; crease: THREE.Texture; tiles: readonly [number, number] };
  folds?: { texture: THREE.Texture; rows: number; weights: THREE.IUniform<number[]> };
  /** Clothes and skin of a person, which wounds and blood show on. */
  bleeds?: boolean;
  /** Many looks in one draw; the corners say which. It stands in for `map`, `normalMap` and `orm`. */
  looks?: { uniforms: Uniforms; defines: Record<string, string> };
}

export type Placement =
  | { kind: 'static'; id?: number }
  | { kind: 'instanced'; object: Kind; marks?: boolean }
  /** One welded buffer whose vertices each name the pose they follow. */
  | { kind: 'slotted'; object: Kind }
  | { kind: 'skinned'; person: number };

/** One draw: a mesh and the material it wears in each pass. */
export interface Batch {
  mesh: THREE.Mesh;
  surface: Surface;
  gbuffer: THREE.RawShaderMaterial | null;
  sun: THREE.RawShaderMaterial | null;
  cube: THREE.RawShaderMaterial | null;
  placement: Placement;
  cut: CutGroup | null;
  base: THREE.IUniform<number>;
  hidden: boolean;
  /** Out of the lens's sight in this frame. It still throws shadows. */
  unseen: boolean;
  /** Where it is this frame. Null means it may be anywhere; static batches leave this to three. */
  bounds: THREE.Sphere | null;
  /** Metres from the eye to its nearest copy, for meshes drawn many times. */
  near: number | null;
  /** Place in the order of drawing, nearest first. */
  turn: number;
  /** Frames since any copy last moved. */
  rest: number;
  /** How much of the shape this frame's view needs, and what the current draw uses. Null for meshes with one version. */
  level: Level | null;
  drawn: Level | null;
}

/** The passes a batch takes part in. */
export interface Passes { seen: boolean; sun: boolean; cube: boolean }
const EVERY: Passes = { seen: true, sun: true, cube: true };

export class SurfaceFactory {
  readonly cutPlanes: Record<CutGroup, THREE.IUniform<THREE.Vector4>>;
  constructor(readonly shared: Uniforms, readonly sunU: Uniforms, readonly cubeU: Uniforms, readonly blood: Uniforms, readonly press: TexturePress, private readonly extra: Record<string, string> = {}) {
    const plane = () => u(new THREE.Vector4(0, 1, 0, 1e6));
    this.cutPlanes = { west: plane(), east: plane(), north: plane(), south: plane(), ceiling: plane(), partition: plane(), column: plane() };
  }

  private pressed(s: Surface): Surface {
    const p = this.press, small = <T extends { map: THREE.Texture }>(m: T): T => ({ ...m, map: p.press(m.map) });
    return {
      ...s, map: p.press(s.map ?? null), normalMap: p.press(s.normalMap ?? null), orm: p.press(s.orm ?? null),
      ...(s.cutMap ? { cutMap: small(s.cutMap) } : {}), ...(s.detail ? { detail: small(s.detail) } : {}),
    };
  }

  batch(geometry: THREE.BufferGeometry, surface: Surface, placement: Placement, passes: Partial<Passes> = {}): Batch {
    const { seen, sun: sunny, cube: near } = { ...EVERY, ...passes };
    const s = this.pressed(surface);
    const defines: Record<string, string> = { ...this.extra };
    const has = (n: string) => geometry.hasAttribute(n);
    if (has('uv')) defines.HAS_UV = '';
    if (has('color')) defines.HAS_COLOR = '';
    if (has('aLayer')) defines.LAYERED = '';
    if (has('aSqueeze')) defines.SPRING = '';
    if (has('aSpan')) defines.CAP = '';
    if (s.map) defines.MAP = '';
    if (s.alpha) defines.ALPHA = '';
    if (s.twoSided) defines.TWO_SIDED = '';
    if (placement.kind === 'static') { defines.STATIC = ''; defines.MARKS_WORLD = ''; }
    if (placement.kind === 'instanced') { defines.INSTANCED = ''; if (placement.marks) defines.MARKS_BODY = ''; }
    if (placement.kind === 'slotted') { defines.INSTANCED = ''; defines.SLOTTED = ''; }
    if (placement.kind === 'skinned') { defines.SKINNED = ''; if (s.morph) defines.MORPH = ''; if (s.folds) defines.FOLDS = ''; if (s.soft) defines.SOFT = ''; if (s.over) defines.OVER = ''; }
    const vertexOnly = { ...defines };
    if (placement.kind === 'slotted' || placement.kind === 'instanced' && placement.object === Kind.Prop) defines.WALLED = '';
    else if (placement.kind === 'instanced') defines.LOOSE = '';
    if (s.normalMap && has('uv')) defines.NORMALMAP = '';
    if (s.orm) { defines.ORM = ''; if (s.ormAo) defines.ORM_AO = ''; }
    if (s.lightMap && has('uv1')) defines.LIGHTMAP = '';
    if (s.procedural) defines.PROCEDURAL = '';
    if (s.cut || s.cutPlane) defines.CUT = '';
    if (s.cutMap) { defines.CUT_MAP = ''; if (s.cutMap.turned) defines.CUT_TURNED = ''; }
    if (s.detail && has('uv')) defines.DETAIL = '';
    if (s.looks) Object.assign(defines, s.looks.defines);
    const person = placement.kind === 'skinned' ? placement.person : 0;
    if (placement.kind === 'skinned' && s.bleeds) defines.BLOOD = '';

    const base = u(0);
    const c = s.color ?? [1, 1, 1], g = s.grain ?? [1, 0, 0];
    const own: Uniforms = {
      uMatId: u(s.mat), uColor: u(new THREE.Vector4(c[0], c[1], c[2], 1)), uRough: u(s.rough ?? 0.8), uMetal: u(s.metal ?? 0),
      uCoat: u(s.coat ?? 0), uSheen: u(s.sheen ?? 0), uAniso: u(s.aniso ?? 0), uNormalScale: u(s.normalScale ?? 1),
      uDust: u(s.dust ?? 0), uClass: u(s.cls ?? 0), uAlphaCut: u(0.5), uMap: u(s.map ?? null), uNormalMap: u(s.normalMap ?? null),
      uOrm: u(s.orm ?? null), uLightMap: u(s.lightMap ?? null), uLightMapScale: u(s.lightMapScale ?? 1),
      uGrain: u(new THREE.Vector4(g[0], g[1], g[2], 1)), uCutMap: u(s.cutMap?.map ?? null), uCutScale: u(new THREE.Vector2(1 / (s.cutMap?.metres[0] ?? 1), 1 / (s.cutMap?.metres[1] ?? 1))),
      uDetail: u(s.detail?.map ?? null), uDetailInfo: u(new THREE.Vector3(...(s.detail?.repeat ?? [1, 1]), s.detail?.strength ?? 0)),
      uBase: base, uPerson: u(person), uKind: u(placement.kind === 'instanced' || placement.kind === 'slotted' ? placement.object : 0),
      uIndex: u(placement.kind === 'static' ? placement.id ?? 0 : 0), ...this.blood,
      ...s.looks?.uniforms,
      ...(s.folds ? { uFolds: u(s.folds.texture), uFoldRows: u(s.folds.rows), uFoldWeight: s.folds.weights } : {}),
      ...(s.over ? { uOver: u(s.over.map((r) => new THREE.Vector3(...r))), uAlong: u(new THREE.Vector3(...(s.along ?? [0, 1, 0]))) } : {}),
      ...(s.soft ? { uSoftRow: u(s.soft.row), uSoftOn: s.soft.on, uCrease: u(s.soft.crease), uCreaseScale: u(new THREE.Vector2(...s.soft.tiles)) } : {}),
      uMorph: u(s.morph?.texture ?? null), uMorphRows: u(s.morph?.rows ?? 0), uMorphWeight: s.morph?.weights ?? u([0, 0, 0, 0, 0, 0, 0, 0]),
      ...(s.cutPlane ? { uCut: s.cutPlane, uCutWith: s.cutPlane } : s.cut ? { uCut: this.cutPlanes[s.cut], uCutWith: this.cutPlanes[s.cutWith ?? s.cut] } : {}),
    };
    const uniforms = { ...this.shared, ...own };
    const side = s.twoSided ? THREE.DoubleSide : THREE.FrontSide;
    const make = (name: string, fs: string, d: Record<string, string>, extra: Uniforms, sd: THREE.Side) => new THREE.RawShaderMaterial({
      name, glslVersion: THREE.GLSL3, defines: d, uniforms: { ...uniforms, ...extra }, side: sd, blending: THREE.NoBlending,
      vertexShader: glsl(surfaceVs), fragmentShader: fs,
    });
    const gbuffer = seen ? make('gbuffer', glsl('#define MARK_SHADING', marksChunk, layersChunk, s.procedural ? blockoutChunk : '', defines.BLOOD === undefined ? '' : woundsChunk, surfaceFs.replace('//BLEED', bloodChunk)), defines, {}, side) : null;
    const shadowSide = s.twoSided ? THREE.DoubleSide : THREE.FrontSide;
    const sun = sunny ? make('sun', glsl(marksChunk, shadowFs), { ...vertexOnly, SHADOW: '' }, this.sunU, shadowSide) : null;
    const cube = near ? make('cube', glsl(marksChunk, shadowFs), { ...vertexOnly, SHADOW: '', CUBE: '' }, this.cubeU, shadowSide) : null;

    const mesh = new THREE.Mesh(geometry, gbuffer ?? undefined);
    mesh.matrixAutoUpdate = false;
    if (placement.kind !== 'static') mesh.frustumCulled = false;
    const levels = levelsOf(geometry), level = levels?.[0] ?? null;
    const batch: Batch = { mesh, surface: s, gbuffer, sun, cube, placement, cut: s.cut ?? null, base, hidden: false, unseen: false, bounds: null, near: null, turn: 0, rest: 0, level, drawn: level };
    if (levels) {
      // People of one model share a geometry, so the range is set at the moment of drawing.
      mesh.onBeforeRender = () => geometry.setDrawRange(batch.drawn!.start, batch.drawn!.count);
      mesh.onAfterRender = () => geometry.setDrawRange(0, levels[0]!.count);
    }
    return batch;
  }
}

/** A skin of clear fluid on a person, which only reflects. `light` holds everything the light and probe chunks read. */
export function clearFilm(geometry: THREE.BufferGeometry, person: number, light: Uniforms): THREE.Mesh {
  const mesh = new THREE.Mesh(geometry, new THREE.RawShaderMaterial({
    name: 'clear', glslVersion: THREE.GLSL3, defines: { SKINNED: '' }, uniforms: { ...light, uPerson: u(person), uKind: u(0), uIndex: u(0) }, side: THREE.DoubleSide,
    depthTest: false, depthWrite: false, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
    vertexShader: glsl(surfaceVs), fragmentShader: glsl(lightChunk, probesChunk, holdChunk, clearFs),
  }));
  mesh.matrixAutoUpdate = mesh.frustumCulled = false;
  return mesh;
}

/** Shares buffers of `g` but carries its own instance count. */
export function instanced(g: THREE.BufferGeometry): THREE.InstancedBufferGeometry {
  const out = new THREE.InstancedBufferGeometry();
  out.index = g.index;
  for (const [k, a] of Object.entries(g.attributes)) out.setAttribute(k, a as THREE.BufferAttribute);
  out.groups = g.groups;
  out.setDrawRange(g.drawRange.start, g.drawRange.count);
  if (levelsOf(g)) out.userData.levels = levelsOf(g);
  out.instanceCount = 0;
  return out;
}
