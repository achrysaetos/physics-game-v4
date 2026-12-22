import type { DamageMesh, ScarView, ShardDef } from '../render/frame';
import { DO, VIEW, type Ask, type Cue, type Deed, type Move, type Reply, type Setup } from './protocol';
import { PASSING, Reel, rewound, run, type Kept } from './reel';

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
  sim_stand(h: number, rounds: number, x: number, y: number, z: number, yaw: number, rise: number): void;
  play_new(h: number, settle: number): number;
  play_input(p: number, kind: number, a: number, b: number, c: number, d: number, e: number, f: number, g: number): void;
  play_run(p: number, ticks: number): void; play_seek(p: number, tick: number): void;
  play_toward(p: number, tick: number, most: number): number;
  play_tick(p: number, which: number): number;
  play_view(p: number, fine: number): void; play_ptr(p: number, which: number): number; play_len(p: number, which: number): number;
  play_count(p: number, which: number): number; play_name(p: number, which: number, i: number): number;
  play_describe(p: number, which: number, i: number): number; play_blob(p: number): number;
  play_body(p: number, person: number, seg: number): number;
  play_where(p: number, person: number, seg: number, axis: number): number;
  play_hash(p: number, high: number): number;
}

/** A stretch of the past worked out again, a picture at every multiple of `gap` base steps and at the end of time, for looking at it slowly. */
interface Strip { from: number; to: number; gap: number; overlay: boolean; fine: boolean; kept: Kept[]; /** The world stands at the last picture or on the way to the next. */ begun: boolean }
/** What is looked at in the past, and which way time was wound last. While it is being wound, the nearest picture will do. */
interface Wish { tick: number; gap: number; way: number; moved: number; loose: boolean; overlay: boolean; fine: boolean; /** The picture on screen is the one. */ met: boolean }

type File = Uint8Array<ArrayBuffer> | null;
/** Clothes and flesh of each person, and the shape of each kind of gun for skin to press on. */
interface Soft { people: Map<string, File[]>; guns: File[] }

/** Pictures wanted this far apart, in base steps, are looked for among those that were shown. Anything slower is worked out again. */
const COARSE = 50;
/** Lengths of a strip, about two dozen pictures at least, and how many are held. */
const STRIPS = [100, 200, 300, 600] as const, HELD = 4;
/** Base steps in one bite of work, and ms the player waits for a moment that is not ready. */
const BITE = 25, WAIT = 6;

/** One running world behind the C interface. Runs in a worker, or straight in the page for captures. */
export class Engine {
  readonly step: number;
  private readonly play: number;
  /** Shape names in the order the renderer knows them. Never shrinks, unlike the world's own list when time goes back. */
  private readonly known = new Map<number, number>();
  private local: number[] = [];
  private scarNames: readonly number[] = [];
  private readonly scars = new Set<number>();
  /** The picture on screen. */
  private now: Kept | null = null;
  private latest: Kept | null = null;
  private readonly reel = new Reel();
  private strips: Strip[] = [];
  private half: Strip | null = null;
  private wish: Wish | null = null;
  private room: ArrayBuffer | null = null;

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
    for (const g of s.stands) x.sim_stand(world, g.rounds, ...g.at, g.yaw, g.rise ?? 0);
    this.play = x.play_new(world, s.settle);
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
    this.x.play_view(this.play, 0);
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

  private get head(): number { return this.x.play_tick(this.play, 1); }
  private get oldest(): number { return this.x.play_tick(this.play, 2); }

  answer(a: Ask): Reply {
    const t0 = performance.now(), was = this.now;
    const next = 'run' in a.move ? this.go(a.move, a.deeds, a.overlay, a.fine) : this.look(a.move.look, a.move.spacing, a.overlay, a.fine);
    if (next) this.now = next;
    const now = this.now!, reply: Reply = {
      n: a.n, ...(next ? this.pack(!was || 'run' in a.move ? next : this.crossed(was, next), a.spare) : { data: null, ends: [], span: 0, spare: a.spare }), tick: now.tick, head: this.head, oldest: this.oldest,
      passed: now.tick - (was ?? now).tick, ...this.news(now.scars), overlay: a.overlay ? now.overlay : null, cost: 0,
    };
    reply.cost = performance.now() - t0;
    return reply;
  }

  /** Lets time run. Whoever acts or lets time run while looking back does it from the moment on screen. */
  private go(move: Extract<Move, { run: number }>, deeds: readonly Deed[], overlay: boolean, fine: boolean): Kept | null {
    const x = this.x, was = this.now;
    if (was && !move.run && !deeds.length && !move.cues?.length) {
      if (this.wish) this.wish = { ...this.wish, tick: was.tick, way: 0, loose: false, overlay, fine, met: true };
      if (overlay) this.trace(was, performance.now() + WAIT);
      // The camera has come near while time stands still.
      if (fine && !was.fine && was.tick === this.tick) return this.closer(was);
      return null;
    }
    this.wish = this.half = null;
    if (was && was.tick !== this.tick) x.play_seek(this.play, was.tick);
    const head = this.head;
    for (const d of deeds) this.do(d);
    let done = 0;
    for (const c of move.cues ?? []) {
      if (c.after > done) x.play_run(this.play, c.after - done);
      done = Math.max(done, c.after);
      this.do(c.on ? this.place(c.deed, c.on) : c.deed);
    }
    if (this.head < head) this.rewrite();
    if (move.run > done) x.play_run(this.play, move.run - done);
    if (was && this.tick === was.tick) return null;
    const next = this.take(was ? this.tick - was.tick : 1, overlay, fine, false);
    this.reel.add(next, this.step);
    this.reel.forget(this.oldest, Infinity);
    if (next.tick === this.head) this.latest = next;
    return next;
  }

  /** The same moment again with the skin of the hands. What only happened on the way to it stays. */
  private closer(was: Kept): Kept {
    const went = PASSING.map((i) => [i, was.views[i]!.slice()] as const), k = this.take(was.span, false, true, false), views = [...k.views];
    for (const [i, v] of went) views[i] = v;
    return { ...k, views, overlay: was.overlay };
  }

  /** What was to come after this moment has not happened any more. */
  private rewrite(): void {
    this.reel.forget(0, this.tick);
    this.strips = [];
    this.latest = this.now;
  }

  /** Adds the overlay to a picture as soon as the world stands there. */
  private trace(k: Kept, until: number): void {
    if (k.overlay) return;
    if (this.half) this.half.begun = false;
    while (this.tick !== k.tick) {
      if (performance.now() > until) return;
      this.x.play_toward(this.play, k.tick, BITE);
    }
    k.overlay = this.sketch();
  }

  private sketch(): Float32Array { return this.blob(this.x.play_describe(this.play, 2, 0)); }

  private blob(n: number): Float32Array { return new Float32Array(this.x.memory.buffer, this.x.play_blob(this.play), n).slice(); }

  /** Copies every view out of the world, with shapes renumbered to the renderer's list. Unless it is to be kept, the next copy may write over it. */
  private take(span: number, overlay: boolean, fine: boolean, keep: boolean): Kept {
    this.x.play_view(this.play, +fine);
    this.learn();
    const from = VIEW.map((_, i) => this.view(i)), n = from.reduce((n, v) => n + v.length, 0);
    const room = keep ? new ArrayBuffer(n * 4) : (this.room = this.room && this.room.byteLength >= n * 4 ? this.room : new ArrayBuffer(Math.ceil(n * 1.25) * 4));
    let at = 0;
    const views = from.map((v) => { const w = new Float32Array(room, at * 4, v.length); w.set(v); at += v.length; return w; });
    const shards = views[VIEW.indexOf('shards')]!;
    for (let i = 0; i < shards.length; i += 8) shards[i] = this.local[shards[i]!]!;
    return { tick: this.tick, span, views, scars: this.scarNames, overlay: overlay ? this.sketch() : null, fine };
  }

  /** A picture of the past, with what flashed and sounded in those passed over on the way there from `was`. */
  private crossed(was: Kept, k: Kept): Kept {
    const gap = this.strips.find((s) => s.kept.includes(k))?.gap, all = gap === undefined ? this.reel.pictures : this.strips.filter((s) => s.gap === gap).sort((a, b) => a.from - b.from).flatMap((s) => s.kept);
    const [a, b] = k.tick > was.tick ? [was, k] : [k, was], passed = all.filter((p) => p.tick > a.tick && p.tick <= b.tick - b.span / 2);
    return k === b ? run([...passed, k], this.step) : rewound([k, ...passed]);
  }

  /** One buffer to send. */
  private pack({ views, span }: Kept, spare: ArrayBuffer | null): Pick<Reply, 'data' | 'ends' | 'span' | 'spare'> {
    const ends: number[] = [];
    let n = 0;
    for (const v of views) ends.push((n += v.length));
    const fits = spare && spare.byteLength >= n * 4, data = new Float32Array(fits ? spare : new ArrayBuffer(Math.ceil(n * 1.25) * 4));
    views.forEach((v, i) => data.set(v, ends[i]! - v.length));
    return { data: data.buffer as ArrayBuffer, ends, span, spare: fits ? null : spare };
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
    const held = sharedLength(this.scarNames.length, scars, (i) => x.play_name(this.play, 0, i) === this.scarNames[i]);
    if (held === this.scarNames.length && held === scars) return;
    const names = this.scarNames.slice(0, held);
    for (let i = held; i < scars; i++) {
      const name = x.play_name(this.play, 0, i);
      if (!this.scars.has(name)) {
        this.scars.add(name);
        this.freshScars.set(name, readScar(this.blob(x.play_describe(this.play, 0, i))));
      }
      names.push(name);
    }
    this.scarNames = names;
  }

  private told: readonly number[] = [];
  private news(names: readonly number[]): Pick<Reply, 'scars' | 'shapes'> {
    const shapes = this.fresh;
    this.fresh = [];
    const same = names === this.told || names.length === this.told.length && names.every((n, i) => n === this.told[i]);
    this.told = names;
    const scars = same ? null : names.map((name) => { const view = this.freshScars.get(name); return view ? { name, view } : { name }; });
    if (!same) for (const n of names) this.freshScars.delete(n);
    return { scars, shapes };
  }

  /** A moment that has been. When it takes longer than the player should wait, the picture stays and it comes with a later question. */
  private look(tick: number, spacing: number, overlay: boolean, fine: boolean): Kept | null {
    const t0 = performance.now(), last = this.wish, now = this.now!, t = Math.min(this.head, Math.max(this.oldest, Math.round(tick))), way = Math.sign(t - (last?.tick ?? now.tick));
    // From here on the newest picture is kept, so nothing may write over it.
    if (!last) this.room = null;
    const resting = !way && (!last || t0 - last.moved > 300);
    const w = this.wish = { tick: t, gap: Math.min(200, Math.max(1, Math.round(spacing))), way: way || (resting ? 0 : last!.way), moved: way ? t0 : last?.moved ?? 0, loose: way !== 0, overlay, fine, met: (t === now.tick || !way && last?.met === true) && (!fine || now.fine) };
    if (w.met) {
      if (overlay && !way) this.trace(now, t0 + WAIT);
      return null;
    }
    let k = this.find(w);
    while (!k && performance.now() < t0 + WAIT) { this.bite(this.strip(w, t)); k = this.find(w); }
    w.met = k !== null && !w.loose;
    return k && (k.tick !== now.tick || k.overlay !== now.overlay && overlay || k.fine && !now.fine) ? k : null;
  }

  private find({ tick, gap, loose, overlay, fine }: Wish): Kept | null {
    if (this.latest?.tick === tick && (!overlay || this.latest.overlay) && (!fine || this.latest.fine)) return this.latest;
    for (const s of this.strips) {
      if (s.gap > gap || overlay && !s.overlay || fine && !s.fine) continue;
      const k = s.kept.reduce((a, b) => (Math.abs(b.tick - tick) < Math.abs(a.tick - tick) ? b : a));
      if (Math.abs(k.tick - tick) <= s.gap / 2) return k;
    }
    const k = gap >= COARSE ? this.reel.at(tick, overlay) : null;
    return k && (loose || Math.abs(k.tick - tick) <= gap / 2 && (!fine || k.fine)) ? k : null;
  }

  /** The strip with the picture nearest to a moment. */
  private strip(w: Wish, tick: number): Strip {
    const long = STRIPS.find((l) => l >= 24 * w.gap) ?? STRIPS.at(-1)!, from = Math.floor(Math.min(Math.round(tick / w.gap) * w.gap, this.head) / long) * long;
    return { from, to: from + long, gap: w.gap, overlay: w.overlay, fine: w.fine, kept: [], begun: false };
  }

  /** One bite of the work that will be wanted next. False when there is none. */
  idle(): boolean {
    const w = this.wish, now = this.now!, exact = (tick: number) => this.find({ ...w!, tick, loose: false }) !== null;
    if (!w) return false;
    if (!w.met && !exact(w.tick)) return this.bite(this.strip(w, w.tick));
    const stays = !w.way || w.met && w.overlay && !now.overlay, ahead = w.tick + w.way * (STRIPS.find((l) => l >= 24 * w.gap) ?? STRIPS.at(-1)!);
    if (!stays && ahead > this.oldest && ahead < this.head && !exact(ahead)) return this.bite(this.strip(w, ahead));
    if (!stays || this.tick === now.tick) return false;
    if (this.half) this.half.begun = false;
    this.x.play_toward(this.play, now.tick, BITE);
    return true;
  }

  private bite(want: Strip): true {
    const x = this.x, h = this.half, s = h && h.from === want.from && h.gap === want.gap && h.overlay === want.overlay && h.fine === want.fine ? h : (this.half = want);
    const oldest = this.oldest, head = this.head, first = Math.min(head, Math.max(oldest, Math.ceil(s.from / s.gap) * s.gap)), last = s.kept.at(-1);
    // Every picture shows what flashed on the way to it, the first one too.
    const from = last?.tick ?? Math.max(oldest, first - s.gap), to = last ? Math.min(last.tick + s.gap, head) : first;
    if (this.tick < from || this.tick > to || !s.begun) {
      s.begun = x.play_toward(this.play, from, BITE) > 0;
      return true;
    }
    x.play_run(this.play, Math.min(BITE, to - this.tick));
    if (this.tick < to) return true;
    s.kept.push(this.take(Math.max(1, to - from), s.overlay, s.fine, true));
    if (to < head && Math.min(to + s.gap, head) < s.to) return true;
    const tick = this.wish?.tick ?? s.from, far = (o: Strip) => Math.max(0, o.from - tick, tick - o.to);
    this.strips = [s, ...this.strips.filter((o) => o.from !== s.from || o.to !== s.to || o.gap !== s.gap).sort((a, b) => far(a) - far(b))].slice(0, HELD);
    this.half = null;
    return true;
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
    const out = { positions: this.many(n * 3), normals: this.many(n * 3), layer: this.many(n), amount: this.many(n) }, seen = this.many(this.one()), sky = new Uint8Array(seen.length * 3);
    seen.forEach((v, i) => { sky[i * 3] = v & 255; sky[i * 3 + 1] = (v >> 8) & 255; sky[i * 3 + 2] = v >> 16; });
    return { ...out, ...(sky.length ? { sky } : {}), index: Uint32Array.from(this.many(this.one() * 3)) };
  }
}

function readScar(f: Float32Array): ScarView {
  const r = new Reader(f), material = r.one(), body = r.one(), frame = r.many(12);
  const [seed, radius, pit, lead, powder, ragged, coats] = r.many(7) as unknown as [number, number, number, number, number, number, number];
  const core = { seed, radius, pit, lead, powder, ragged, strata: r.many(coats * 2) };
  const through = r.one() === 1, cuts = Array.from({ length: r.one() }, () => ({ frame: r.many(12), deep: r.one(), outline: r.many(r.one() * 2) }));
  return { material, body, frame, core, through, cuts, ...r.mesh() };
}

function readShape(f: Float32Array): ShardDef {
  const r = new Reader(f), material = r.one();
  if (!r.one()) { const mesh = r.mesh(); return r.one() ? { material, ...mesh, from: { body: r.one(), face: r.many(12), lay: r.many(12) } } : { material, ...mesh }; }
  const [centreU, centreV, thick, pitch, strikeU, strikeV, seed] = r.many(7) as unknown as [number, number, number, number, number, number, number];
  return { material, raft: { centreU, centreV, thick, pitch, strikeU, strikeV, seed, outline: r.many(r.one() * 2) } };
}
