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
export const LIGHT = VIEW.indexOf('light'), GLOW = VIEW.indexOf('glow'), EVENTS = VIEW.indexOf('events');

/** Moments in the order of time. */
export class Reel {
  private readonly all: Kept[] = [];

  /** How many are older than `tick`. */
  private before(tick: number): number {
    let a = 0, b = this.all.length;
    while (a < b) { const m = (a + b) >> 1; if (this.all[m]!.tick < tick) a = m + 1; else b = m; }
    return a;
  }

  /** Keeps a copy, sharing every view that is still the same as in the moment before. */
  add(k: Kept): void {
    const i = this.before(k.tick), last = this.all[i - 1], next = this.all[i];
    if (next && next.tick - k.tick < k.span / 2 || last && k.tick - last.tick < k.span / 2) return;
    this.all.splice(i, 0, { ...k, views: k.views.map((v, j) => { const w = last?.views[j]; return w && same(v, w) ? w : v.slice(); }) });
  }

  /** The nearest moment, if they lie no further than `gap` apart there. */
  at(tick: number, gap: number, overlay: boolean): Kept | null {
    const i = this.before(tick), b = this.all[i], a = b?.tick === tick ? b : this.all[i - 1];
    if (!a || !b || b.tick - a.tick > gap) return null;
    const k = tick - a.tick < b.tick - tick ? a : b;
    return overlay && !k.overlay ? null : k;
  }

  /** What was shown between two moments, without either. */
  between(a: number, b: number): Kept[] { return this.all.slice(this.before(Math.min(a, b) + 1), this.before(Math.max(a, b))); }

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

export function join(list: readonly Float32Array[]): Float32Array {
  if (list.length === 1) return list[0]!;
  const all = new Float32Array(list.reduce((n, a) => n + a.length, 0));
  let n = 0;
  for (const a of list) { all.set(a, n); n += a.length; }
  return all;
}
