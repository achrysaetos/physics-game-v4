import { VIEW } from './protocol';

/** One moment, as it was shown or could have been. */
export interface Kept {
  tick: number;
  /** Base steps its flashes and noises were gathered over. */
  span: number;
  views: readonly Float32Array[];
  scars: readonly number[];
  overlay: Float32Array | null;
  /** With the skin of the hands point by point. */
  fine: boolean;
}

/** Which views only say what happened since the picture before. */
const LIGHT = VIEW.indexOf('light'), GLOW = VIEW.indexOf('glow'), EVENTS = VIEW.indexOf('events');
/** What only happens on the way to a picture. */
export const PASSING: readonly number[] = [LIGHT, GLOW, EVENTS];
const NONE = new Float32Array(0);

/** Pictures at least this far apart, in base steps, are kept while time runs. */
const APART = 75;

/** What was shown in the last ten seconds, in the order of time, with nothing left out between two pictures. */
export class Reel {
  private readonly all: Kept[] = [];
  /** Pictures since the last one that was kept. */
  private row: Kept[] = [];

  /** How many are older than `tick`. */
  private before(tick: number): number {
    let a = 0, b = this.all.length;
    while (a < b) { const m = (a + b) >> 1; if (this.all[m]!.tick < tick) a = m + 1; else b = m; }
    return a;
  }

  /** Takes in the next picture of time running on. It is copied, sharing every view that is still the same as in the one kept before. */
  add(k: Kept, step: number): void {
    const i = this.before(k.tick), last = this.all[i - 1], next = this.all[i];
    if (this.row.length && this.row.at(-1)!.tick !== k.tick - k.span) this.row = [];
    if (next && (next.tick === k.tick || next.tick - next.span <= k.tick - k.span)) { this.row = []; return; }
    if (last && k.tick - last.tick < APART) { this.row.push({ ...k, views: k.views.map((v, j) => (PASSING.includes(j) ? v.slice() : NONE)) }); return; }
    const all = run([...this.row, k], step);
    this.row = [];
    this.all.splice(i, 0, { ...all, views: all.views.map((v, j) => { const w = last?.views[j]; return w && same(v, w) ? w : v.slice(); }) });
  }

  /** The nearest moment, where nothing is missing between the ones around it. */
  at(tick: number, overlay: boolean): Kept | null {
    const i = this.before(tick), b = this.all[i], a = b?.tick === tick ? b : this.all[i - 1];
    if (!a || !b || a !== b && b.tick - b.span > a.tick) return null;
    const k = tick - a.tick < b.tick - tick ? a : b;
    return overlay && !k.overlay ? null : k;
  }

  get pictures(): readonly Kept[] { return this.all; }

  forget(older: number, newer: number): void {
    this.all.splice(this.before(newer + 1));
    this.all.splice(0, this.before(older));
  }

  get size(): { pictures: number; bytes: number } {
    const seen = new Set(this.all.flatMap((k) => k.views));
    return { pictures: this.all.length, bytes: [...seen].reduce((n, v) => n + v.byteLength, 0) };
  }
}

function same(a: Float32Array, b: Float32Array): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

/** The last of several pictures in a row, with everything that flashed and sounded since before the first. `step` is the length of a base step. */
export function run(row: readonly Kept[], step: number): Kept {
  const k = row.at(-1)!;
  if (row.length === 1) return k;
  const start = row[0]!.tick - row[0]!.span, events = join(row.map((k) => k.views[EVENTS]!));
  let o = 0;
  for (const k of row) for (const end = o + k.views[EVENTS]!.length; o < end; o += 16) events[o + 1]! += (k.tick - k.span - start) * step;
  return { ...k, span: k.tick - start, views: k.views.map((v, i) => (i === EVENTS ? events : i === LIGHT || i === GLOW ? join(row.map((s) => s.views[i]!)) : v)) };
}

/** The same the other way round: the first of them, with the light of the others. Noises are only heard forward. */
export function rewound(row: readonly Kept[]): Kept {
  const k = row[0]!;
  return { ...k, span: row.reduce((n, s) => n + s.span, 0), views: k.views.map((v, i) => (i === EVENTS ? NONE : i === LIGHT || i === GLOW ? join(row.map((s) => s.views[i]!)) : v)) };
}

function join(list: readonly Float32Array[]): Float32Array {
  if (list.length === 1) return list[0]!;
  const all = new Float32Array(list.reduce((n, a) => n + a.length, 0));
  let n = 0;
  for (const a of list) { all.set(a, n); n += a.length; }
  return all;
}
