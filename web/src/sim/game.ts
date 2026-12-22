import type { FrameInput, PersonView, RoomSpec, ScarView, ShardDef, WorldDefs } from '../render/frame';
import materialsText from '../../../spec/materials.json?raw';
import roomText from '../../../spec/room.json?raw';
import pistolText from '../../../spec/pistol.json?raw';
import { VIEW, type Ask, type Cast, type Deed, type FromWorker, type Move, type Reply, type Setup, type ToWorker, type ViewName } from './protocol';

const files = import.meta.glob<string>('../../../spec/people/*.json', { query: '?raw', import: 'default', eager: true });
const personFile = (id: string) => files[`../../../spec/people/${id}.json`] ?? '';
const AIR = { nx: 48, ny: 13, nz: 30 };

export interface Spot { id: string; at?: readonly [number, number, number]; yaw?: number; limp?: boolean }
export interface Moment { frame: FrameInput; tick: number; head: number; oldest: number; passed: number; ids: Float32Array; overlay: Float32Array | null; cost: number }

/** The learned balance controller, when one has been put in place. */
export async function brain(base: string): Promise<string | null> {
  const url = `${base}brain.bin`, r = await fetch(url, { method: 'HEAD' }).catch(() => null);
  return r?.ok && !r.headers.get('content-type')?.includes('html') ? url : null;
}

/** The page's side of the simulation: asks the worker for pictures and turns them into what the renderer reads. */
export class Game {
  readonly world: WorldDefs;
  readonly gunSounds: GunFile['sounds'];
  readonly builds: (Build & { id: number })[];
  private readonly shapes: ShardDef[] = [];
  private readonly scars = new Map<number, ScarView>();
  private scarList: ScarView[] = [];
  private spare: ArrayBuffer | null = null;
  private asked = 0;
  private waiting: { yes: (r: Reply) => void; no: (e: Error) => void } | null = null;
  private last: ArrayBuffer | null = null;

  private constructor(private readonly worker: Worker, readonly room: RoomSpec, readonly people: readonly Cast[], readonly step: number, readonly props: number[], readonly segments: number[][]) {
    const pistol = JSON.parse(pistolText) as GunFile;
    this.gunSounds = pistol.sounds;
    this.builds = people.map((p, id) => ({ id, ...(JSON.parse(p.def) as Build) }));
    this.world = {
      materials: JSON.parse(materialsText), room, bodyMeshes: room.props.map((p) => p.mesh), people: people.map((p) => p.id),
      guns: [{ id: pistol.id, parts: pistol.parts.map((p) => p.node) }], shardDefs: this.shapes,
    };
    worker.onmessage = ({ data }: MessageEvent<FromWorker>) => {
      const w = this.waiting;
      this.waiting = null;
      if ('reply' in data) w?.yes(data.reply); else if ('failed' in data) w?.no(new Error(data.failed));
    };
  }

  static async start(base: string, spots: readonly Spot[] | null, settle = 1.2, brain: string | null = null): Promise<Game> {
    const room = JSON.parse(roomText) as RoomSpec & { spawns: { shooter: Spawn; people: Spawn[] } };
    const cast: Cast[] = (spots ?? [{ id: 'p01', at: room.spawns.shooter.pos, yaw: room.spawns.shooter.yaw }, ...room.spawns.people.slice(0, 1).map((s, i) => ({ id: `p0${i + 2}`, at: s.pos, yaw: s.yaw }))])
      .map((s) => ({ id: s.id, def: personFile(s.id), x: s.at?.[0] ?? 0, y: s.at?.[1] ?? 0, z: s.at?.[2] ?? 0, yaw: s.yaw ?? 0, ...(s.limp ? { limp: true } : {}) }));
    const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
    const setup: Setup = { wasm: new URL(`${base}sim.wasm`, document.baseURI).href, materials: materialsText, room: roomText, people: cast, brain: brain && new URL(brain, document.baseURI).href, settle };
    const ready = await new Promise<{ step: number; props: number[]; segments: number[][] }>((yes, no) => {
      worker.onmessage = ({ data }: MessageEvent<FromWorker>) => { if ('ready' in data) yes(data.ready); else if ('failed' in data) no(new Error(data.failed)); };
      worker.onerror = (e) => no(new Error(e.message));
      worker.postMessage({ setup } satisfies ToWorker);
    });
    return new Game(worker, room, cast, ready.step, ready.props, ready.segments);
  }

  get busy(): boolean { return this.waiting !== null; }

  /** One picture. Only one question at a time; the arrays of the moment before last are used again. */
  async ask(move: Move, deeds: readonly Deed[] = [], overlay = false): Promise<Moment> {
    if (this.waiting) throw new Error('still working on the last picture');
    const ask: Ask = { n: ++this.asked, deeds, move, overlay, spare: this.spare };
    this.spare = null;
    const reply = await new Promise<Reply>((yes, no) => {
      this.waiting = { yes, no };
      this.worker.postMessage({ ask } satisfies ToWorker, ask.spare ? [ask.spare] : []);
    });
    this.spare = this.last;
    this.last = reply.data;
    return this.unpack(reply);
  }

  private unpack(r: Reply): Moment {
    this.shapes.push(...r.shapes);
    if (r.scars) {
      for (const s of r.scars) if (s.view) this.scars.set(s.name, s.view);
      this.scarList = r.scars.map((s) => this.scars.get(s.name)!);
    }
    const view = (n: ViewName) => { const i = VIEW.indexOf(n), from = i ? r.ends[i - 1]! : 0; return new Float32Array(r.data, from * 4, r.ends[i]! - from); };
    const bones = view('bones'), fingers = view('fingers'), face = view('face'), wounds = view('wounds'), guns = view('guns'), haze = view('air');
    const people = this.world.people.map((_, i): PersonView => {
      const mine: number[] = [];
      for (let k = 0; k < wounds.length; k += 9) if (wounds[k] === i) mine.push(...wounds.subarray(k + 1, k + 9));
      return { bones: bones.subarray(i * 154, i * 154 + 154), fingers: fingers.subarray(i * 10, i * 10 + 10), face: face.subarray(i * 6, i * 6 + 6), wounds: new Float32Array(mine) };
    });
    const width = 7 * (1 + this.world.guns[0]!.parts.length);
    const frame: FrameInput = {
      time: r.tick * this.step, dt: Math.max(0, r.passed) * this.step, paused: r.passed === 0, world: this.world, bodies: view('bodies'), people,
      guns: Array.from({ length: Math.floor(guns.length / width) }, (_, i) => guns.subarray(i * width, (i + 1) * width)),
      rounds: view('rounds'), bullets: view('bullets'), shards: view('shards'), marks: view('marks'), scars: this.scarList, grains: view('grains'), light: view('light'), events: view('events'),
      air: haze.length ? { ...AIR, density: Uint8Array.from(haze, (h) => Math.min(255, h * 127.5)) } : null, panes: view('panes'),
    };
    return { frame, tick: r.tick, head: r.head, oldest: r.oldest, passed: r.passed, ids: view('ids'), overlay: r.overlay, cost: r.cost };
  }
}
interface GunFile { id: string; parts: { node: string }[]; sounds: { id: number; name: string }[] }
interface Build { height: number; mass: number; sex: 'm' | 'f' }
interface Spawn { pos: [number, number, number]; yaw: number }
