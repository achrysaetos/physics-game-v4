import type { RoomSpec } from '../render/frame';
import { DO, type Deed } from '../sim/protocol';
import type { Spot } from './cursor';
import { add, clamp, meet, sub, type Sight, type V3 } from './space';

/** Strength of the hand in newtons, pulling and pushing. The simulation gives light things less. */
const PULL = 1400, PUSH = 800;

/** The hand tool: it holds a thing by a point and pulls that point after the pointer, or puts a palm to it and pushes. */
export class Grip {
  private goal: V3 | null = null;
  /** From where the line of sight meets the plane to the goal, and whether that plane lies level. */
  private off: V3 = [0, 0, 0];
  private flat: boolean | null = null;
  private pushing = false;

  constructor(private readonly room: RoomSpec) {}

  /** The hand has hold of something, and where it means to bring it. */
  get holding(): boolean { return this.goal !== null; }
  get at(): V3 | null { return this.goal; }
  get busy(): boolean { return this.holding || this.pushing; }

  grab(on: Spot, body: number): Deed {
    this.goal = on.point;
    this.flat = null;
    return [DO.grab, body, ...on.point, PULL];
  }

  /** Into the surface, as a palm would, and away from the lens. */
  push(on: Spot, body: number, s: Sight): Deed {
    const [x, z] = [s.ahead[0] * 0.6 - on.normal[0], s.ahead[2] * 0.6 - on.normal[2]], n = Math.hypot(x, z) || 1;
    this.goal = null;
    this.pushing = true;
    return [DO.push, body, ...on.point, x / n, z / n, PUSH];
  }

  release(): Deed {
    this.goal = null;
    this.pushing = false;
    return [DO.release];
  }

  /** Where the pointer pulls it: over the floor at the height it has, or up and down with `lift`. With `still` it stays where it is, while the view is turned. */
  haul(s: Sight, lift: boolean, still: boolean): Deed | null {
    if (!this.goal) return null;
    const flat = !lift && Math.abs(s.ahead[1]) > 0.2, met = meet(s, this.goal, flat ? [0, 1, 0] : [s.ahead[0], 0, s.ahead[2]]);
    if (met) {
      if (still || flat !== this.flat) { this.flat = flat; this.off = sub(this.goal, met); }
      const [w, h, d] = this.room.size, p = add(met, this.off);
      this.goal = [clamp(p[0], -w / 2, w / 2), clamp(p[1], 0, h), clamp(p[2], -d / 2, d / 2)];
    }
    return [DO.haul, ...this.goal];
  }
}
