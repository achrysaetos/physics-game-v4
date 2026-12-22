import { STRIDE } from '../render/frame';
import type { Moment } from '../sim/game';
import type { Spot } from './cursor';
import { dot, length, sub, type Sight, type V3 } from './space';

/** Hips, chest, head and knees: the pointer is at somebody when it is near one of them. */
const JOINTS = [0, 3, 5, 15, 19];
/** The pointer is at somebody this near, m, stays with him up to the second, and leaves him for one who is nearer by the third. */
const NEAR = 0.35, OFF = 0.7, NEARER = 0.15;
/** Who was hit is watched from the first to the second, s from the hit, so that winding back shows the hit too. */
const BEFORE = 1, AFTER = 6;

/** Whom nothing may hide: whoever the pointer is at, and whoever was hit last. */
export class Watch {
  private pointed = -1;
  private hits: { who: number; tick: number }[] = [];

  /** `step` is one tick in seconds. */
  constructor(private readonly me: number, private readonly step: number) {}

  /** `was` is the moment of the last picture, `s` the line of sight through the pointer. */
  look(now: Moment, was: Moment, s: Sight, under: Spot | null): number[] {
    const { people } = now.frame, second = 1 / this.step;
    this.hits = this.hits.filter((h) => h.tick <= now.head);
    people.forEach((p, who) => {
      if (now.tick > was.tick && holes(p.wounds) > holes(was.frame.people[who]?.wounds) && !this.hits.some((h) => h.who === who && h.tick > was.tick && h.tick <= now.tick)) this.hits.push({ who, tick: now.tick });
    });
    const hit = this.hits.filter((h) => now.tick > h.tick - BEFORE * second && now.tick < h.tick + AFTER * second).sort((a, b) => a.tick - b.tick).at(-1)?.who ?? -1;

    const off = people.map(({ bones: b }, i) => (i === this.me ? Infinity : Math.min(...JOINTS.map((k) => aside(s, [b[k * 7]!, b[k * 7 + 1]!, b[k * 7 + 2]!])))));
    const near = off.indexOf(Math.min(...off)), at = off[this.pointed] ?? Infinity;
    if (under?.hit.kind === 'person' && under.hit.index !== this.me) this.pointed = under.hit.index;
    else if (off[near]! < NEAR && off[near]! < at - NEARER) this.pointed = near;
    else if (at > OFF) this.pointed = -1;
    return [...new Set([this.me, this.pointed, hit])].filter((i) => i >= 0);
  }
}

/** Bullet holes. Blood on a palm is no hit. */
const holes = (w?: Float32Array): number => { let n = 0; if (w) for (let i = 0; i < w.length; i += STRIDE.wounds) n += +(w[i + 11] === 0); return n; };

/** How far a point is from a line of sight, m. */
function aside({ from, way }: Sight, p: V3): number {
  const d = sub(p, from), far = dot(d, way);
  return far > 0 ? length(sub(d, [way[0] * far, way[1] * far, way[2] * far])) : Infinity;
}
