/**
 * What the renderer reads each frame. The layouts are the ones in docs/CONTRACTS.md.
 * Every Float32Array holds exactly `count * stride` numbers and is only read during `render()`.
 */
import type { Area } from '../world/area';

export const SEGMENTS = [
  'pelvis', 'abdomen', 'thorax', 'chest', 'neck', 'head',
  'clav_l', 'uarm_l', 'farm_l', 'hand_l',
  'clav_r', 'uarm_r', 'farm_r', 'hand_r',
  'thigh_l', 'shank_l', 'foot_l', 'toes_l',
  'thigh_r', 'shank_r', 'foot_r', 'toes_r',
] as const;
export type Segment = (typeof SEGMENTS)[number];

export const STRIDE = {
  bodies: 8, bones: 7, pose: 7, rounds: 9, bullets: 8, shards: 8,
  marks: 14, grains: 8, light: 9, events: 16, panes: 8, wounds: 12, clouds: 11, glow: 11, folds: 8,
} as const;

/** Broken material is geometry (`scars`); only what lies on a surface is a mark. */
export const MARK = { blood: 6, smear: 7, rub: 8, spill: 10 } as const;

/**
 * `marks[].body`: -1 is the fixed room in world space, 0..n is an index into `bodies` with the
 * mark in that body's local space, and PERSON_MARK_BASE + person * 32 + segment is a person's
 * segment with the mark in rest-pose space relative to the segment's joint.
 */
export const PERSON_MARK_BASE = 100000;

/**
 * `grains[].kind` is one of these + 16 * the row of spec/materials.json it came from. The first six are
 * the failure crate's `GrainKind`; dust and sparks come as `clouds` and `glow` instead. `size` is a radius in metres, `heat` 0 cold to 1 glowing.
 */
export const GRAIN = { dust: 0, crumb: 1, splinter: 2, spark: 3, fibre: 4, mist: 5 } as const;

/** What a vertex of broken material shows: the failure crate's `Layer`. */
export const LAYER = {
  face: 0, broken: 1, crushed: 2, paperTorn: 3, bareMetal: 4, copperSmear: 5, leadSmear: 6,
  splitWood: 7, glassEdge: 8, thread: 9, behind: 10, crack: 11, dent: 12, stretched: 13,
} as const;

export const EVENT = {
  impact: 1, slide: 2, roll: 3, muzzle: 4, gunPart: 5, bulletHit: 6, bulletPass: 7,
  craze: 8, shatter: 9, wound: 10, breath: 11, cloth: 12, crack: 13,
} as const;

export interface PersonView {
  /** 22 x 7: joint centre xyz, rotation from rest xyzw. */
  bones: Float32Array;
  /** For thumb, index, middle, ring and little finger, left hand, then right: bend of the three joints and swing of the root to the side, radians. 40. */
  fingers: Float32Array;
  /** lids, jaw, grimace, gaze yaw, gaze pitch, pallor, brow_knit, brow_raise, squint, snarl, mouth_stretch. */
  face: Float32Array;
  /**
   * Places that show blood, 12 each: segment, xyz in rest space relative to the segment's joint, radius m, blood lost so far mL,
   * age s, seed, the way out in rest space xyz, kind (0 a bullet's way in, 1 its way out, 2 blood on a palm).
   */
  wounds?: Float32Array;
  /** Where every node of the clothes and flesh is, four words each as `Soft::show` in sim/src/soft/mod.rs packs them. Empty: all as skinned. */
  soft?: Float32Array;
}

/** (1 + parts) x 7: the frame's pose, then each part in the order of `parts` in the gun's spec. A part with rotation 0, 0, 0, 0 is not there: a magazine on the floor is a gun of which only that is left. */
export type GunView = Float32Array;

export interface AirGrid {
  nx: number; ny: number; nz: number;
  /** Extinction per metre; x fastest, then y, then z. */
  density: Float32Array;
}

export interface FrameInput {
  /** World time in simulated seconds. */
  time: number;
  /** Simulated seconds covered since the last frame that was drawn. */
  dt: number;
  /** The same moment as the last frame. Send that frame again, unchanged, and the picture sharpens instead of moving. */
  paused?: boolean;
  world: WorldDefs;
  bodies: Float32Array;
  people: readonly PersonView[];
  guns: readonly GunView[];
  /** `heat` 0 at room temperature to 1 just fired; from 0.12 up an empty case smokes. */
  rounds: Float32Array;
  bullets: Float32Array;
  /** 8 each: index into `world.shardDefs`, position, quaternion. */
  shards: Float32Array;
  /** `size` is a radius and `depth` how deep it goes, both in metres. For blood `depth` is the thickness of the film. Only ever grows, except on a rewind. */
  marks: Float32Array;
  /** Cardboard boxes that have given: index into `world.bodyMeshes`, what is left of width, height and depth, how far each of four flaps is bent. */
  folds?: Float32Array;
  /**
   * Real holes, craters and dents, oldest first. Each entry is compared by identity, so keep the same
   * object for the same scar; dropping entries off the end (a rewind) is cheap.
   */
  scars?: readonly ScarView[];
  grains: Float32Array;
  /** Smoke and dust as Gaussian clouds: middle, covariance xx yy zz xy xz yz in m2, extinction area in m2, row of spec/materials.json or -1 for gun smoke. */
  clouds: Float32Array;
  /** Hot gas and sparks since the last frame: middle, covariance, joules given off as heat glow, kelvin. */
  glow: Float32Array;
  /** The same gas as one lamp for each shot, to light the room: middle, way of the bore, joules, kelvin, how far it spreads (m, standard deviation). */
  light: Float32Array;
  /** The renderer reads none of these. */
  events: Float32Array;
  air: AirGrid | null;
  /** Per pane, 8 each: state 0 whole, 1 crazed, 2 gone; impact u, v (m from the pane centre); seed; seconds since crazing; mean width of a die (0 means 8 mm); spare x2. */
  panes: Float32Array;
}

/** The failure crate's `Mesh`. */
export interface DamageMesh {
  positions: Float32Array;
  normals: Float32Array;
  /** Per vertex, a `LAYER`. Left out, every vertex shows the material's own face. */
  layer?: ArrayLike<number>;
  /** Per vertex, how much of a smear or crack is there, 0..1. */
  amount?: ArrayLike<number>;
  /** Per vertex, three bytes, 127 is zero: which way light still gets in, as long as the share of it that does. Left out, all of it does. */
  sky?: Uint8Array;
  index: ArrayLike<number>;
}

/** What a scar takes out of one flat face. */
export interface Cut {
  /** Origin, u, v, n. */
  frame: Float32Array;
  /** How far the break goes in, for faces that lie hidden behind this one. */
  deep: number;
  /** u, v pairs. */
  outline: Float32Array;
}

/** How the inside of a break looks, beyond its shape: the failure crate's `Core`. */
export interface Core {
  seed: number;
  /** Mean radius of the broken part, and of what the nose crushed. */
  radius: number; pit: number;
  /** 0..1: bullet metal left in the middle, and powder thrown on the face round it. */
  lead: number; powder: number;
  /** Unevenness of the edge, finer than the mesh, m. */
  ragged: number;
  /** From the face down, pairs: a material (24 base coat, 25 tile adhesive) and the depth it ends at. */
  strata: ArrayLike<number>;
}

/** The failure crate's `Scar::geometry()`. Vertices are in the entry frame: x along u, y along v, z out of the face. */
export interface ScarView extends DamageMesh {
  /** Row of spec/materials.json. */
  material: number;
  /** -1 for the room, else an index into `bodies`; `frame` is then in that body's own space. */
  body: number;
  /** Entry frame: origin, u, v, n. */
  frame: Float32Array;
  core: Core;
  /** The entry face first, then any face round a corner that broke off with it. */
  cuts: readonly Cut[];
  /** The last cut is the far face. */
  through: boolean;
}

/**
 * A clump of tempered glass, the failure crate's `Shard` with its `Dice`. The renderer works out the dice
 * itself, so do not send their triangles. Pose: `centre` at the origin, x along u, y along v, z out of the pane.
 */
export interface Raft {
  /** Corners in pane coordinates (metres from the pane's centre), convex, counter-clockwise. */
  outline: Float32Array;
  centreU: number; centreV: number;
  thick: number;
  /** Mean width of a die. */
  pitch: number;
  /** Where the pane was first struck. */
  strikeU: number; strikeV: number;
  seed: number;
}
/** Where a piece broke off: the prop or -1 for the room, the frame of the hit in its space, and the piece's own axes in that frame. */
export interface Origin { body: number; face: Float32Array; lay: Float32Array }
/** A mesh with `from` still wears the face of what it broke off, on its `LAYER.face`. */
export type ShardDef = { material: number } & ((DamageMesh & { from?: Origin }) | { raft: Raft });

/** Things that rarely change. Append-only while a world lives; a new object means a new world. */
export interface WorldDefs {
  materials: readonly { id: string }[];
  room: RoomSpec;
  /** Places loaded beside the shop. Their panes and props are numbered on from the shop's, area by area. */
  areas?: readonly Area[];
  /** `bodies[].def` to a node name in props.glb. */
  bodyMeshes: readonly string[];
  /** `people[i]` to the id of its GLB. */
  people: readonly string[];
  /** `guns[i]` to the GLB id and the node name of each part. */
  guns: readonly { id: string; parts: readonly string[] }[];
  shardDefs: readonly ShardDef[];
}

export type Vec3 = readonly [number, number, number];
export type Quat = readonly [number, number, number, number];
export type CutGroup = 'west' | 'east' | 'north' | 'south' | 'ceiling' | 'partition' | 'column';

export type PropShape = { pos?: Vec3; quat?: Quat } & ({ box: Vec3 } | { cyl: readonly [number, number] } | { hull: readonly Vec3[] });

export interface RoomSpec {
  size: Vec3;
  sun: { dir: Vec3; lux: number; kelvin: number };
  solids: readonly {
    id: string; mat: string; shape: 'box' | 'hull'; size?: Vec3; pos?: Vec3; quat?: Quat;
    points?: readonly Vec3[]; thick?: number; cut?: CutGroup | null; grain?: Vec3; look?: string;
  }[];
  panes: readonly { id: string; mat: string; pos: Vec3; quat: Quat; size: Vec3; cut?: CutGroup | null }[];
  props: readonly { id: string; mesh: string; mat: string; mass: number; pos: Vec3; quat: Quat; shapes?: readonly PropShape[]; carton?: boolean }[];
}

export interface CameraState {
  position: Vec3;
  target: Vec3;
  /** Vertical field of view, radians. */
  fovY: number;
  /** Metres along the view axis; the target's distance when left out. */
  focus?: number;
  /** f-number on a 24 mm high sensor. 0 gives a pinhole. */
  fStop?: number;
}

export interface OverlayItems {
  /** 7 each: a xyz, b xyz, colour index. */
  lines?: Float32Array;
  /** 5 each: xyz, radius px, colour index. */
  points?: Float32Array;
  /** 7 each: tail xyz, vector xyz, colour index. */
  arrows?: Float32Array;
  /** 8 each: centre xyz, axis xyz scaled so that its length is the sweep in radians, radius m, colour index. */
  arcs?: Float32Array;
  polygons?: readonly { points: Float32Array; color: number }[];
}
export const OVERLAY_COLORS = [
  0xffffff, 0xffc247, 0x4fc3ff, 0xff6b57, 0x7be08a, 0xc79bff, 0x9aa4ad,
] as const;

export interface RenderOptions {
  /** Photographic exposure in EV100. */
  ev?: number;
  /** Fraction of the frame interval the shutter is open. */
  shutter?: number;
  overlay?: OverlayItems | null;
  /** How dusty the still air is; 1 is a shop where people have been sanding. */
  haze?: number;
  /** 0 lets the wall stand, 1 cuts it away; left out, the camera decides. */
  cut?: Partial<Record<CutGroup, number>>;
  /** Real seconds since the last picture. With it, what stands free in the room takes a moment to make way and to come back. */
  dt?: number;
  /** How far a simplified shape may stray on screen, as a multiple of a quarter of a pixel. 0 always draws every triangle. */
  detail?: number;
  /** Points that the inner wall and the column must not hide. They are cut away while they stand before one of them. */
  keep?: Vec3[];
  /** People, by their place in `FrameInput.people`, whom nothing in the room may hide. The inner wall, the column and big loose things are cut down while they do. */
  watch?: readonly number[];
  /** The loose thing the player has in hand, by its place in `FrameInput.bodies`. It is never left out, nor what it is over. */
  hold?: number;
  /** Development timings. Never for the player's view. */
  perf?: boolean;
  debug?: DebugView;
}
export type DebugView =
  | 'albedo' | 'normal' | 'rough' | 'irradiance' | 'ao' | 'sun' | 'velocity' | 'ssr' | 'air' | 'flash'
  /** The finished picture before the film: (log2(exposed light) + 10) / 16 in each channel. */
  | 'linear';

/** What lies under a pixel. Glass panes are looked through, as an eye would. */
export interface PickResult {
  point: [number, number, number];
  normal: [number, number, number];
  distance: number;
  hit:
    | { kind: 'room' }
    | { kind: 'prop'; index: number }
    | { kind: 'person'; index: number; segment: number }
    | { kind: 'gun'; index: number; part: number }
    | { kind: 'round'; index: number }
    | { kind: 'shard'; index: number };
}
