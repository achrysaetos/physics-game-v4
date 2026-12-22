import type { FrameInput, OverlayItems, PersonView, RoomSpec, ScarView, ShardDef, WorldDefs } from '../render/frame';
import { STRIDE } from '../render/frame';
import { join, type Area, type Spawn } from '../world/area';
import materialsText from '../../../spec/materials.json?raw';
import roomText from '../../../spec/room.json?raw';
import { VIEW, type Ask, type Cast, type Deed, type FromWorker, type Move, type Reply, type Setup, type ToWorker, type ViewName, type Stand } from './protocol';

const files = import.meta.glob<string>('../../../spec/people/*.json', { query: '?raw', import: 'default', eager: true });
const personFile = (id: string) => files[`../../../spec/people/${id}.json`] ?? '';
const AIR = { nx: 48, ny: 13, nz: 30 };

export interface Spot { id: string; at?: readonly [number, number, number]; yaw?: number; limp?: boolean; /** Rounds in the pistol in hand. */ armed?: number; /** Balanced by rule instead of by the learned controller. */ untaught?: boolean }
export interface Moment { frame: FrameInput; tick: number; head: number; oldest: number; ids: Float32Array; overlay: OverlayItems | null; cost: number }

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
  private readonly kinds: WorldDefs['guns'];
  private readonly guns: WorldDefs['guns'][number][];
  private readonly scars = new Map<number, ScarView>();
  private scarList: ScarView[] = [];
  private spare: ArrayBuffer | null = null;
  private asked = 0;
  private waiting: { yes: (r: Reply) => void; no: (e: Error) => void } | null = null;
  private last: ArrayBuffer | null = null;
  private now: Moment | null = null;

  private constructor(private readonly worker: Worker, readonly room: RoomSpec, readonly areas: readonly Area[], readonly people: readonly Cast[], readonly step: number, readonly props: number[], readonly segments: number[][]) {
    this.kinds = GUNS.map((g) => ({ id: g.id, parts: g.parts.map((p) => p.node) }));
    // The renderer loads the guns that are named here before it opens. So far everyone holds a pistol.
    this.guns = this.kinds.slice(0, 1);
    this.gunSounds = [...new Map(GUNS.flatMap((g) => g.sounds).map((s) => [s.id, s])).values()].sort((a, b) => a.id - b.id);
    this.builds = people.map((p, id) => ({ id, ...(JSON.parse(p.def) as Build) }));
    this.world = {
      materials: JSON.parse(materialsText), room, ...(areas.length && { areas }), bodyMeshes: [room, ...areas].flatMap((r) => r.props.map((p) => p.mesh)), people: people.map((p) => p.id),
      guns: this.guns, shardDefs: this.shapes,
    };
    worker.onmessage = ({ data }: MessageEvent<FromWorker>) => {
      const w = this.waiting;
      this.waiting = null;
      if ('reply' in data) w?.yes(data.reply); else if ('failed' in data) w?.no(new Error(data.failed));
    };
  }

  static async start(base: string, spots: readonly Spot[] | null, settle = 1.2, brain: string | null = null, areas: readonly Area[] = [], stands: readonly Stand[] = []): Promise<Game> {
    const room = JSON.parse(roomText) as RoomSpec & { spawns: { shooter: Spawn; people: Spawn[] } };
    const { shooter, people } = areas.findLast((a) => a.spawns)?.spawns ?? room.spawns;
    const all: readonly Spot[] = spots ?? [{ id: 'shooter', at: shooter.pos, yaw: shooter.yaw, armed: 15 }, ...people.slice(0, 4).map((s, i) => ({ id: `p0${i + 1}`, at: s.pos, yaw: s.yaw }))];
    const cast = all.map(({ id, at = [0, 0, 0], yaw = 0, limp, armed, untaught }): Cast => ({ id, def: personFile(id), x: at[0], y: at[1], z: at[2], yaw, limp, armed, untaught }));
    const worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
    const setup: Setup = { wasm: new URL(`${base}sim.wasm`, document.baseURI).href, materials: materialsText, room: areas.length ? JSON.stringify(join(room, areas)) : roomText, people: cast, stands, brain: brain && new URL(brain, document.baseURI).href, soft: new URL(`${base}people/soft/`, document.baseURI).href, fields: ['pistol'].map((k) => new URL(`${base}guns/${k}.field`, document.baseURI).href), settle };
    const ready = await new Promise<{ step: number; props: number[]; segments: number[][] }>((yes, no) => {
      worker.onmessage = ({ data }: MessageEvent<FromWorker>) => { if ('ready' in data) yes(data.ready); else if ('failed' in data) no(new Error(data.failed)); };
      worker.onerror = (e) => no(new Error(e.message));
      worker.postMessage({ setup } satisfies ToWorker);
    });
    return new Game(worker, room, areas, cast, ready.step, ready.props, ready.segments);
  }

  close(): void { this.worker.terminate(); }

  get busy(): boolean { return this.waiting !== null; }

  /** One picture. Only one question at a time; the arrays of the moment before last are used again. */
  async ask(move: Move, deeds: readonly Deed[] = [], overlay = false, fine = true): Promise<Moment> {
    if (this.waiting) throw new Error('still working on the last picture');
    const ask: Ask = { n: ++this.asked, deeds, move, overlay, fine, spare: this.spare };
    this.spare = null;
    const reply = await new Promise<Reply>((yes, no) => {
      this.waiting = { yes, no };
      this.worker.postMessage({ ask } satisfies ToWorker, ask.spare ? [ask.spare] : []);
    });
    this.learn(reply);
    const { tick, head, oldest, cost } = reply, drawn = reply.overlay && sketch(reply.overlay);
    if (reply.data) {
      this.spare = this.last;
      this.last = reply.data;
      const { frame, ids } = this.unpack(reply, reply.data);
      return (this.now = { frame, ids, tick, head, oldest, overlay: drawn, cost });
    }
    this.spare = reply.spare;
    const { frame, ids } = this.now!;
    return (this.now = { frame: { ...frame, paused: true }, ids, tick, head, oldest, overlay: drawn, cost });
  }

  private learn(r: Reply): void {
    this.shapes.push(...r.shapes);
    if (!r.scars) return;
    for (const s of r.scars) if (s.view) this.scars.set(s.name, s.view);
    this.scarList = r.scars.map((s) => this.scars.get(s.name)!);
  }

  private unpack(r: Reply, data: ArrayBuffer): Pick<Moment, 'frame' | 'ids'> {
    const view = (n: ViewName) => { const i = VIEW.indexOf(n), from = i ? r.ends[i - 1]! : 0; return new Float32Array(data, from * 4, r.ends[i]! - from); };
    const bones = view('bones'), fingers = view('fingers'), face = view('face'), wounds = view('wounds'), guns = view('guns'), haze = view('air'), soft = view('soft');
    let node = 0;
    const mien = face.length / this.world.people.length;
    const people = this.world.people.map((_, i): PersonView => {
      const mine: number[] = [];
      for (let k = 0; k < wounds.length; k += STRIDE.wounds + 1) if (wounds[k] === i) mine.push(...wounds.subarray(k + 1, k + 1 + STRIDE.wounds));
      const nodes = soft[node++]!, from = node;
      node += nodes * 4;
      return { soft: soft.subarray(from, node), bones: bones.subarray(i * 154, i * 154 + 154), fingers: fingers.subarray(i * 40, i * 40 + 40), face: face.subarray(i * mien, i * mien + mien), wounds: new Float32Array(mine) };
    });
    // A magazine on the floor counts as a gun of which nothing else is there, so the list of guns grows with them.
    const held: Float32Array[] = [];
    for (let i = 0; i < guns.length;) {
      const n = guns[i + 1]! * 7;
      this.guns[held.length] = this.kinds[guns[i]!]!;
      held.push(guns.subarray(i + 2, i + 2 + n));
      i += 2 + n;
    }
    const frame: FrameInput = {
      time: r.tick * this.step, dt: r.span * this.step, paused: r.passed === 0, world: this.world, bodies: view('bodies'), people,
      guns: held,
      rounds: view('rounds'), bullets: view('bullets'), shards: view('shards'), marks: view('marks'), folds: view('folds'), scars: this.scarList, grains: view('grains'), light: view('light'), clouds: view('clouds'), glow: view('glow'), events: view('events'),
      air: haze.length ? { ...AIR, density: haze } : null, panes: view('panes'),
    };
    return { frame, ids: view('ids') };
  }
}
/** Reads what `overlay` in sim/src/view.rs wrote. */
function sketch(f: Float32Array): OverlayItems {
  let at = 5;
  const next = (n: number) => f.subarray(at, (at += n));
  const [lines, points, arrows, arcs] = [0, 1, 2, 3].map((i) => next(f[i]!)) as [Float32Array, Float32Array, Float32Array, Float32Array];
  const polygons = Array.from({ length: f[4]! }, () => { const [color, n] = next(2) as unknown as [number, number]; return { color, points: next(3 * n) }; });
  return { lines, points, arrows, arcs, polygons };
}
/** The guns in the order of their kinds in the simulation. Contacts have the same numbers in all of them. */
const specs = import.meta.glob<GunFile>('../../../spec/{pistol,carbine,shotgun}.json', { import: 'default', eager: true });
const GUNS = ['pistol', 'carbine', 'shotgun'].flatMap((id) => specs[`../../../spec/${id}.json`] ?? []);
interface GunFile { id: string; parts: { node: string }[]; sounds: { id: number; name: string }[] }
interface Build { height: number; mass: number; sex: 'm' | 'f' }
