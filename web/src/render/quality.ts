/** What a frame may ask of the GPU. */
export interface Tier {
  /** Shaded pixels along one pixel of the finished picture. */
  scale: number;
  /** Steps of light through the air, occlusion slices, taps in the sun's soft edge, taps in the lens blur. */
  effort: readonly [air: number, slices: number, sun: number, lens: number];
  /** Cost of a full laptop frame, 1 for the finest tier. Shadow maps, triangles and the last steps at full size cost the same on all. */
  work: number;
}
/** Resolution goes first, because the frames before fill it in; the taps follow only when the pixels have become few. */
export const TIERS: readonly Tier[] = [
  { scale: 1, effort: [16, 2, 16, 48], work: 1 },
  { scale: 0.85, effort: [16, 2, 16, 48], work: 0.81 },
  { scale: 0.72, effort: [14, 2, 14, 40], work: 0.65 },
  { scale: 0.62, effort: [12, 2, 12, 36], work: 0.55 },
  { scale: 0.54, effort: [12, 1, 12, 32], work: 0.47 },
  { scale: 0.47, effort: [10, 1, 10, 28], work: 0.41 },
  { scale: 0.4, effort: [8, 1, 8, 24], work: 0.37 },
];
export const FINEST = TIERS[0]!;

/** Milliseconds from one picture to the next that a machine should hold. Sixty a second on a coarse picture looks worse than a little less on a sharp one. */
export const STEADY = 1000 / 48;
/** Most screens show sixty a second, and anything less comes in uneven steps there. It is held where the picture stays this fine. */
const EVERY = 1000 / 60, FINE = 3;

/** Picks the finest tier that keeps up, and moves between tiers seldom enough not to be seen. */
export class Governor {
  private level = 0;
  private held = 0;               // frames until the next change is allowed
  private seen = 0;
  private gaps = 0;
  private took = 0;
  private calm = 0;               // frames in which the level held
  private patience = 300;         // frames of calm before a finer one is tried
  private aim: number;            // milliseconds from one picture to the next that it holds now

  /** @param budget milliseconds from one picture to the next. */
  constructor(private readonly budget: number) { this.aim = budget; }

  get tier(): Tier { return TIERS[this.level]!; }
  /** The picture itself is too large for this machine: at its full size too few of its pixels would be shaded. */
  get strained(): boolean { return this.aim === this.budget && this.level >= 3; }

  /** Starts from a measurement: `time` draws in the current tier and says how many milliseconds a picture takes when they follow each other. */
  try(time: () => number): void {
    // The coarsest first, so that a slow machine does not wait long for its answer.
    this.level = TIERS.length - 1;
    this.aim = this.budget;
    for (let k = 0; k < 4; k++) {
      const ms = time(), even = this.fitting(ms, EVERY);
      this.aim = even <= FINE ? EVERY : this.budget;
      const next = even <= FINE ? even : this.fitting(ms, this.budget);
      if (next === this.level) return;
      const back = next > this.level;
      this.level = next;
      if (back) return;
    }
  }

  /** Call once a frame, with the time since the last one and how long a picture took from its first command to its last pixel. */
  frame(interval: number, took: number): void {
    // Tab switches and loading are not slow drawing.
    if (interval > 250) { this.seen = 0; return; }
    if (this.held > 0) { this.held--; return; }
    if (!this.seen) this.gaps = this.took = 0;
    this.seen++; this.gaps += interval; this.took += Math.min(took, 250);
    if (this.seen < 45) return;
    const { seen, gaps } = this;
    this.seen = 0;
    // Where pictures are done before the next is due, something else holds the game up, and a coarser picture would not help.
    if (gaps > seen * this.aim * (this.aim < this.budget ? 1.04 : 1.12) && this.took > gaps) {
      if (this.aim < this.budget && this.level >= FINE) { this.aim = this.budget; this.go(this.level); }
      else if (this.level < TIERS.length - 1) this.go(this.level + 1);
      this.patience = Math.min(this.patience * 2, 7200);
    } else {
      if (this.level <= FINE && gaps < seen * EVERY * 1.03) this.aim = EVERY;
      if ((this.calm += seen) >= this.patience && this.level > 0) this.go(this.level - 1);
    }
  }

  /** The finest level that would fit, when the current one takes `ms`. */
  private fitting(ms: number, budget: number): number {
    const l = TIERS.findIndex((t) => (ms * t.work) / this.tier.work <= budget * 0.9);
    return l < 0 ? TIERS.length - 1 : l;
  }
  private go(level: number): void { this.level = level; this.held = 20; this.calm = 0; }
}

/** Pixels of the finished picture: past the first a laptop gains nothing the eye can see, the second is for machines that struggle. */
export const PICTURE = { full: 2.2e6, small: 1.5e6 } as const;
/** Canvas pixels along one of the page's, for a screen that has `screen` of them there. */
export const sharpness = (width: number, height: number, screen: number, most: number): number => Math.min(screen, 1.5, Math.max(0.8, Math.sqrt(most / (width * height))));
