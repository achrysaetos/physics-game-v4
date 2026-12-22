import type { DamageMesh, ScarView, ShardDef } from '../render/frame';
import { DO, VIEW, type Ask, type Cue, type Deed, type Reply, type Setup } from './protocol';

interface Exports {
  memory: WebAssembly.Memory;
  sim_alloc(n: number): number; sim_dealloc(p: number, n: number): void;
  sim_new(m: number, mn: number, r: number, rn: number, hz: number): number;
  sim_dt(h: number): number;
  sim_add_person(h: number, p: number, n: number, kind: number, x: number, y: number, z: number, yaw: number): number;
  sim_person_brain(h: number, person: number, p: number, n: number): number;
  sim_person_soft(h: number, person: number, p: number, n: number): number;
  sim_gun_field(h: number, kind: number, p: number, n: number): number;
  sim_person_tone(h: number, person: number, tone: number): void;
  sim_arm(h: number, person: number, rounds: number, kind: number): void;
  play_new(h: number, settle: number): number;
  play_input(p: number, kind: number, a: number, b: number, c: number, d: number, e: number, f: number, g: number): void;
  play_run(p: number, ticks: number): void; play_seek(p: number, tick: number): void;
  play_tick(p: number, which: number): number;
  play_view(p: number): void; play_ptr(p: number, which: number): number; play_len(p: number, which: number): number;
  play_count(p: number, which: number): number; play_name(p: number, which: number, i: number): number;
  play_describe(p: number, which: number, i: number): number; play_blob(p: number): number;
  play_body(p: number, person: number, seg: number): number;
  play_where(p: number, person: number, seg: number, axis: number): number;
  play_hash(p: number, high: number): number;
}

/** A picture kept while looking back, so that time can run backward without working it out again. */
interface Kept { tick: number; data: Float32Array; ends: number[]; scars: number; }

type File = Uint8Array<ArrayBuffer> | null;
/** Clothes and flesh of each person, and the shape of each kind of gun for skin to press on. */
interface Soft { people: Map<string, File[]>; guns: File[] }

/** Base steps between two saved worlds in sim/src/play.rs. */
const KEY = 600;
/** Which views only say what happened since the last picture. */
const FRESH = new Set([VIEW.indexOf('light'), VIEW.indexOf('events')]);

/** One running world behind the C interface. Runs in a worker, or straight in the page for captures. */
export class Engine {
  readonly step: number;
  private readonly play: number;
  private shown = 0;
  /** Shape names in the order the renderer knows them. Never shrinks, unlike the world's own list when time goes back. */
  private readonly known = new Map<number, number>();
  private local: number[] = [];
  private scarNames: number[] = [];
  private readonly scars = new Set<number>();
  private kept: Kept[] = [];
  private keptOf = { key: -1, spacing: 0 };

  static async load(s: Setup): Promise<Engine> {
    const response = await fetch(s.wasm);
    if (!response.ok) throw new Error(`${s.wasm}: ${response.status}`);
    const { instance } = await WebAssembly.instantiate(await response.arrayBuffer(), {});
    let brain: Uint8Array<ArrayBuffer> | null = null;
    if (s.brain) {
      const weights: ArrayBuffer = await fetch(s.brain).then((r) => r.arrayBuffer());
      brain = new Uint8Array(weights);
    }
    // A page server may answer for a missing file with a page of its own.
    const whole = async (url: string) => { const r = await fetch(url), b = r.ok ? new Uint8Array(await r.arrayBuffer()) : null; return b?.[0] === 0x53 && b[1] === 0x4f ? b : null; };
    const soft: Soft = { people: new Map(), guns: [] };
    if (s.soft) await Promise.all([
      ...[...new Set(s.people.map((p) => p.id))].map(async (id) => soft.people.set(id, await Promise.all(['cage', 'flesh'].map((k) => whole(`${s.soft}${id}.${k}`))))),
      ...s.fields.map(async (url, kind) => { soft.guns[kind] = await whole(url); }),
    ]);
    return new Engine(instance.exports as unknown as Exports, s, brain, soft);
  }

  private constructor(private readonly x: Exports, private readonly s: Setup, brain: Uint8Array<ArrayBuffer> | null, soft: Soft) {
    const text = (t: string) => new TextEncoder().encode(t) as Uint8Array<ArrayBuffer>;
    const world = this.lend(text(s.materials), (m, mn) => this.lend(text(s.room), (r, rn) => x.sim_new(m, mn, r, rn, 0)));
    this.step = x.sim_dt(world);
    soft.guns.forEach((file, kind) => { if (file && !this.lend(file, (b, n) => x.sim_gun_field(world, kind, b, n))) throw new Error(`unreadable shape of gun ${kind}`); });
    for (const p of s.people) {
      const i = this.lend(text(p.def), (d, n) => x.sim_add_person(world, d, n, 0, p.x, p.y, p.z, p.yaw));
      if (brain && !p.untaught && !this.lend(brain, (b, n) => x.sim_person_brain(world, i, b, n))) throw new Error('unreadable balance controller');
      for (const file of soft.people.get(p.id) ?? []) if (file && !this.lend(file, (b, n) => x.sim_person_soft(world, i, b, n))) throw new Error(`unreadable clothes or flesh of ${p.id}`);
      if (p.limp) x.sim_person_tone(world, i, 0);
      if (p.armed !== undefined) x.sim_arm(world, i, p.armed, 0);
    }
    this.play = x.play_new(world, s.settle);
    this.shown = this.tick;
  }

  private lend<T>(b: Uint8Array<ArrayBuffer>, use: (p: number, n: number) => T): T {
    const p = this.x.sim_alloc(b.length);
    new Uint8Array(this.x.memory.buffer, p, b.length).set(b);
    try { return use(p, b.length); } finally { this.x.sim_dealloc(p, b.length); }
  }

  get tick(): number { return this.x.play_tick(this.play, 0); }
  get hash(): string { return [1, 0].map((h) => this.x.play_hash(this.play, h).toString(16).padStart(8, '0')).join(''); }

  /** Body ids of the room's props, in the order of the room file. */
  props(): number[] {
    this.x.play_view(this.play);
    return Array.from(this.view(VIEW.indexOf('ids')));
  }

  /** Body id of every segment of every person. */
  segments(): number[][] { return this.s.people.map((_, p) => Array.from({ length: 22 }, (_, k) => this.x.play_body(this.play, p, k))); }

  private view(i: number): Float32Array { return new Float32Array(this.x.memory.buffer, this.x.play_ptr(this.play, i), this.x.play_len(this.play, i)); }

  do(d: Deed): void { this.x.play_input(this.play, d[0], d[1] ?? 0, d[2] ?? 0, d[3] ?? 0, d[4] ?? 0, d[5] ?? 0, d[6] ?? 0, d[7] ?? 0); }

  /** Turns a point given relative to a segment, world directions, into one in the world. */
  private place(d: Deed, on: NonNullable<Cue['on']>): Deed {
    const out = [...d] as [number, ...number[]];
    if (d[0] === DO.shove || d[0] === DO.grab) out[1] = this.x.play_body(this.play, on.person, on.segment);
    for (let k = 0; k < 3; k++) out[2 + k] = (out[2 + k] ?? 0) + this.x.play_where(this.play, on.person, on.segment, k);
    return out;
  }

  answer(a: Ask): Reply {
    const t0 = performance.now();
    let picture: Kept;
    if ('run' in a.move) {
      // Whoever acts or lets time run while looking back does it from the moment on screen.
      if (this.shown !== this.tick) this.x.play_seek(this.play, this.shown);
      for (const d of a.deeds) this.do(d);
      let done = 0;
      for (const c of a.move.cues ?? []) {
        if (c.after > done) this.x.play_run(this.play, c.after - done);
        done = Math.max(done, c.after);
        this.do(c.on ? this.place(c.deed, c.on) : c.deed);
      }
      if (a.move.run > done) this.x.play_run(this.play, a.move.run - done);
      picture = this.take(a.spare);
      this.kept = [];
      this.keptOf.key = -1;
    } else picture = this.look(a.move.look, a.move.spacing, a.spare);
    const passed = picture.tick - this.shown;
    this.shown = picture.tick;
    const reply: Reply = {
      n: a.n, data: picture.data.buffer as ArrayBuffer, ends: picture.ends, tick: picture.tick, head: this.x.play_tick(this.play, 1), oldest: this.x.play_tick(this.play, 2),
      passed, ...this.news(picture.scars), overlay: a.overlay ? this.blob(this.x.play_describe(this.play, 2, 0)) : null, cost: 0,
    };
    reply.cost = performance.now() - t0;
    return reply;
  }

  private blob(n: number): Float32Array { return new Float32Array(this.x.memory.buffer, this.x.play_blob(this.play), n).slice(); }

  /** Copy every view out of the world, with shapes renumbered to the renderer's list. */
  private take(spare: ArrayBuffer | null): Kept {
    this.x.play_view(this.play);
    this.learn();
    const views = VIEW.map((_, i) => this.view(i)), ends: number[] = [];
    let n = 0;
    for (const v of views) ends.push((n += v.length));
    const data = spare && spare.byteLength >= n * 4 ? new Float32Array(spare) : new Float32Array(Math.ceil(n * 1.25));
    views.forEach((v, i) => data.set(v, ends[i]! - v.length));
    const at = VIEW.indexOf('shards');
    for (let i = ends[at - 1]!; i < ends[at]!; i += 8) data[i] = this.local[data[i]!]!;
    return { tick: this.tick, data, ends, scars: this.scarNames.length };
  }

  private fresh: ShardDef[] = [];
  private freshScars = new Map<number, ScarView>();

  /** Describe shapes and scars that have come into being, once each. */
  private learn(): void {
    const x = this.x, defs = x.play_count(this.play, 1), scars = x.play_count(this.play, 0);
    this.local.length = sharedLength(this.local.length, defs, (i) => this.known.get(x.play_name(this.play, 1, i)) === this.local[i]);
    for (let i = this.local.length; i < defs; i++) {
      const name = x.play_name(this.play, 1, i);
      let k = this.known.get(name);
      if (k === undefined) {
        k = this.known.size;
        this.known.set(name, k);
        this.fresh.push(readShape(this.blob(x.play_describe(this.play, 1, i))));
      }
      this.local.push(k);
    }
    this.scarNames.length = sharedLength(this.scarNames.length, scars, (i) => x.play_name(this.play, 0, i) === this.scarNames[i]);
    for (let i = this.scarNames.length; i < scars; i++) {
      const name = x.play_name(this.play, 0, i);
      if (!this.scars.has(name)) {
        this.scars.add(name);
        this.freshScars.set(name, readScar(this.blob(x.play_describe(this.play, 0, i))));
      }
      this.scarNames.push(name);
    }
  }

  private told: number[] = [];
  private news(count: number): Pick<Reply, 'scars' | 'shapes'> {
    const shapes = this.fresh;
    this.fresh = [];
    const names = this.scarNames.slice(0, count);
    const same = names.length === this.told.length && names.every((n, i) => n === this.told[i]);
    this.told = names;
    const scars = same ? null : names.map((name) => { const view = this.freshScars.get(name); return view ? { name, view } : { name }; });
    if (!same) for (const n of names) this.freshScars.delete(n);
    return { scars, shapes };
  }

  /** Pictures between two saved worlds are worked out once, going forward, and then shown in any order. */
  private look(tick: number, spacing: number, spare: ArrayBuffer | null): Kept {
    const x = this.x, head = x.play_tick(this.play, 1), oldest = x.play_tick(this.play, 2);
    const t = Math.min(head, Math.max(oldest, Math.round(tick))), key = Math.floor(t / KEY), gap = Math.max(1, Math.round(spacing));
    if (key !== this.keptOf.key || gap < this.keptOf.spacing) {
      this.keptOf = { key, spacing: gap };
      this.kept = [];
      const from = Math.max(oldest, key * KEY), to = Math.min(head, (key + 1) * KEY);
      x.play_seek(this.play, from);
      this.kept.push(this.take(null));
      for (let at = from; at < to;) {
        const n = Math.min(gap, to - at);
        x.play_run(this.play, n);
        at += n;
        this.kept.push(this.take(null));
      }
    }
    let best = this.kept[0]!;
    for (const k of this.kept) if (Math.abs(k.tick - t) < Math.abs(best.tick - t)) best = k;
    const n = best.ends.at(-1)!, data = spare && spare.byteLength >= n * 4 ? new Float32Array(spare) : new Float32Array(Math.ceil(n * 1.25));
    data.set(best.data.subarray(0, n));
    const ends = [...best.ends];
    // Standing still or going back, nothing new flashes or sounds.
    if (best.tick <= this.shown) for (const i of FRESH) data.fill(0, i ? ends[i - 1] : 0, ends[i]);
    return { ...best, data, ends };
  }
}

function sharedLength(have: number, now: number, same: (i: number) => boolean): number {
  let n = Math.min(have, now);
  while (n > 0 && !same(n - 1)) n--;
  return n;
}

/** Reads the blobs of `scar` and `def` in sim/src/view.rs. */
class Reader {
  private i = 0;
  constructor(private readonly f: Float32Array) {}
  one(): number { return this.f[this.i++]!; }
  many(n: number): Float32Array { this.i += n; return this.f.slice(this.i - n, this.i); }
  mesh(): DamageMesh {
    const n = this.one();
    return { positions: this.many(n * 3), normals: this.many(n * 3), layer: this.many(n), amount: this.many(n), index: Uint32Array.from(this.many(this.one() * 3)) };
  }
}

function readScar(f: Float32Array): ScarView {
  const r = new Reader(f), material = r.one(), body = r.one(), frame = r.many(12), cut = r.many(r.one() * 2);
  const back = r.one() ? { frame: r.many(12), cut: r.many(r.one() * 2) } : undefined;
  return { material, body, frame, cut, ...(back ? { back } : {}), ...r.mesh() };
}

function readShape(f: Float32Array): ShardDef {
  const r = new Reader(f), material = r.one();
  if (!r.one()) return { material, ...r.mesh() };
  const [centreU, centreV, thick, pitch, strikeU, strikeV, seed] = r.many(7) as unknown as [number, number, number, number, number, number, number];
  return { material, raft: { centreU, centreV, thick, pitch, strikeU, strikeV, seed, outline: r.many(r.one() * 2) } };
}
