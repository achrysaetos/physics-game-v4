import type { PickResult } from '../render';
import { STRIDE, type FrameInput, type Vec3 } from '../render/frame';
import { add, dot, meet, sub, turn, type Sight, type V3 } from './space';

type Hit = PickResult['hit'];
/** Where everything that moves was in one picture. */
export type Poses = Pick<FrameInput, 'bodies' | 'guns'> & { people: readonly { bones: Float32Array }[] };
/** A place on a thing, in the world as it is now. */
export interface Spot { hit: Hit; point: V3; normal: V3 }

/** Copies the poses, because the arrays of a moment are used again before the graphics card answers. */
export const posesOf = (f: FrameInput): Poses => ({ bodies: f.bodies.slice(), guns: f.guns.map((g) => g.slice()), people: f.people.map((p) => ({ bones: p.bones.slice() })) });

/** The pose a hit is fixed to, or null when it stays where it is or is not there now. */
function frameOf(h: Hit, at: Poses): [Float32Array, number] | null {
  switch (h.kind) {
    case 'prop': return h.index * STRIDE.bodies < at.bodies.length ? [at.bodies, h.index * STRIDE.bodies + 1] : null;
    case 'person': { const p = at.people[h.index]; return p ? [p.bones, h.segment * STRIDE.bones] : null; }
    case 'gun': { const g = at.guns[h.index], o = h.part * STRIDE.pose; return g?.subarray(o + 3, o + 7).some(Boolean) ? [g, o] : null; }
    default: return null;
  }
}

/**
 * A place that keeps to the thing it lies on. The graphics card says what was under the pointer a few pictures ago; until it says more,
 * the pointer slides over the surface found last.
 */
export class Mark {
  /** In the axes of the thing if it is on one, and where that was in the world when last seen. */
  private on: { hit: Hit; point: V3; normal: V3; moves: boolean; last: Spot } | null = null;

  set(p: Spot, at: Poses): void {
    const f = frameOf(p.hit, at);
    this.on = { hit: p.hit, moves: f !== null, last: p, point: f ? turn(f[0], f[1], sub(p.point, origin(f)), true) : p.point, normal: f ? turn(f[0], f[1], p.normal, true) : p.normal };
  }

  clear(): void { this.on = null; }

  spot(at: Poses): Spot | null {
    if (!this.on) return null;
    const { hit, point, normal, moves } = this.on, f = moves ? frameOf(hit, at) : null;
    if (f) this.on.last = { hit, point: add(origin(f), turn(f[0], f[1], point)), normal: turn(f[0], f[1], normal) };
    return this.on.last;
  }

  /** Slides along to where the line of sight meets the surface now, at most `far` metres nearer or further. */
  slide(at: Poses, s: Sight, far: number): Spot | null {
    const was = this.spot(at);
    if (!was) return null;
    const level = dot(sub(was.point, s.from), s.ahead) / dot(s.way, s.ahead), met = dot(s.way, was.normal) < -0.12 ? meet(s, was.point, was.normal) : null;
    const t = met ? Math.min(level + far, Math.max(level - far, dot(sub(met, s.from), s.way))) : level;
    const spot = { ...was, point: add(s.from, s.way, t) };
    this.set(spot, at);
    return spot;
  }
}

const origin = ([p, o]: [Float32Array, number]): Vec3 => [p[o]!, p[o + 1]!, p[o + 2]!];
