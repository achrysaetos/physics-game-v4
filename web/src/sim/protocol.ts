import type { ScarView, ShardDef } from '../render/frame';

/** What the player or a script does, by the numbers of `input` in sim/src/play.rs. */
export const DO = { walk: 1, aim: 2, trigger: 3, reload: 4, drop: 5, grab: 6, haul: 7, release: 8, shove: 9, steady: 11, push: 12, squeeze: 13, pump: 14, feed: 15, cases: 16, shot: 100 } as const;
export type Deed = readonly [kind: number, ...args: number[]];
/** A scripted deed: base steps after the last picture, and where on whom, if its point (arguments 2 to 4) sits on a person. */
export interface Cue { after: number; deed: Deed; on?: { person: number; segment: number } }

/** The arrays of `Views` in sim/src/view.rs, in its order. */
export const VIEW = ['bodies', 'bones', 'fingers', 'face', 'wounds', 'guns', 'rounds', 'bullets', 'shards', 'marks', 'grains', 'light', 'events', 'panes', 'air', 'ids', 'clouds', 'glow', 'soft'] as const;
export type ViewName = (typeof VIEW)[number];

export interface Cast { id: string; def: string; x: number; y: number; z: number; yaw: number; limp?: boolean | undefined; armed?: number | undefined; untaught?: boolean | undefined }

/** A pump gun on a stand that shoulders it and works it: rounds, its bore at the bolt, and which way it points. */
export interface Stand { rounds: number; at: readonly [number, number, number]; yaw: number; rise?: number | undefined }

export interface Setup {
  wasm: string;
  materials: string;
  room: string;
  people: readonly Cast[];
  stands: readonly Stand[];
  /** Weights of the balance controller, when there are any. */
  brain: string | null;
  /** Folder of the clothes' cages, `<id>.cage`, and of what flesh hangs on, `<id>.flesh`; without one both stay as skinned. */
  soft: string | null;
  /** The shape of each kind of gun, for skin that closes on it. */
  fields: readonly string[];
  /** Seconds the room gets to come to rest before it is shown. */
  settle: number;
}

/** How the clock moves for one picture. */
export type Move =
  /** Base steps onward. While looking back this plays the past again until it catches up with the present. */
  | { run: number; cues?: readonly Cue[] }
  /** To a moment that has been, for looking only; ask again until it comes. `spacing` is how far apart, in base steps, pictures are wanted. */
  | { look: number; spacing: number };

export interface Ask { n: number; deeds: readonly Deed[]; move: Move; overlay: boolean; /** Near enough to see the skin of a hand give way. */ fine: boolean; spare: ArrayBuffer | null }

export interface Reply {
  n: number;
  /** All views end to end, and where each one ends, in floats. Null when the picture is the same as before. */
  data: ArrayBuffer | null; ends: number[];
  /** Base steps over which this picture gathered its light and noises. */
  span: number;
  /** The buffer sent along, when it was not needed. */
  spare: ArrayBuffer | null;
  tick: number; head: number; oldest: number;
  /** Base steps since the last picture; 0 when it is the same moment, negative when time went back. */
  passed: number;
  /** Names of all scars in order, and the ones not seen before. */
  scars: { name: number; view?: ScarView }[] | null;
  /** Shapes that were not known before, to be put at the end of the list. */
  shapes: ShardDef[];
  /** As `overlay` in sim/src/view.rs writes it. */
  overlay: Float32Array | null;
  /** ms the simulation took. */
  cost: number;
}
export type ToWorker = { setup: Setup } | { ask: Ask };
export type FromWorker = { ready: { step: number; tick: number; props: number[]; segments: number[][] } } | { reply: Reply } | { failed: string };
