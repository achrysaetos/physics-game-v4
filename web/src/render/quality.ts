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

/** Picks the tier that keeps frames inside the budget, and moves between tiers seldom enough not to be seen. */
export class Governor {
  private level = 0;
  private held = 0;               // frames until the next change is allowed
  private late: boolean[] = [];
  private ceiling = 0;            // finest level worth trying again for now
  private patience = 600;
  private calm = 0;
  private refresh = 1000 / 60;

  /** @param budget GPU milliseconds a frame may cost. */
  constructor(private readonly budget: number) {}

  get tier(): Tier { return TIERS[this.level]!; }
  /** The picture itself is too large for this machine, however few of its pixels are shaded. */
  get strained(): boolean { return this.level >= 4; }

  /** Starts from a measurement: `time` draws a frame in the current tier and says how many milliseconds it took. */
  try(time: () => number): void {
    // The coarsest first, so that a slow machine does not wait long for its answer.
    this.level = TIERS.length - 1;
    for (let k = 0; k < 2; k++) {
      const ms = time();
      this.level = this.fitting(ms, 0.8);
      if (this.level === TIERS.length - 1) return;
    }
  }

  /** Call once a frame. `gpu` is null where the browser has no timer; then only missed frames tell. */
  frame(interval: number, gpu: number | null): void {
    // Tab switches and loading are not slow drawing.
    if (interval > 250) { this.late = []; return; }
    if (this.held > 0) { this.held--; return; }
    if (gpu !== null) this.byCost(gpu); else this.byMisses(interval);
  }

  /** The finest level that would take at most `share` of the budget, when the current one takes `ms`. */
  private fitting(ms: number, share: number): number {
    const l = TIERS.findIndex((t) => (ms * t.work) / this.tier.work <= this.budget * share);
    return l < 0 ? TIERS.length - 1 : l;
  }

  private byCost(gpu: number): void {
    if (gpu > this.budget) this.go(Math.max(this.fitting(gpu, 0.92), Math.min(this.level + 1, TIERS.length - 1)), 40);
    else if (this.fitting(gpu, 0.85) < this.level) { if (++this.calm > 90) this.go(this.level - 1, 40); }
    else this.calm = 0;
  }

  private byMisses(interval: number): void {
    this.late.push(interval > this.refresh * 1.4);
    if (this.late.length < 45) return;
    const misses = this.late.filter(Boolean).length / this.late.length;
    if (misses > 0.15 && this.level < TIERS.length - 1) {
      // The last step up did not hold: wait longer before the next try.
      if (this.level < this.ceiling) this.patience = Math.min(this.patience * 2, 7200);
      this.ceiling = this.level + 1; this.go(this.level + 1, 10);
    } else if (this.late.length >= 90) {
      this.calm = misses < 0.02 ? this.calm + 90 : 0;
      if (this.level > 0 && this.calm >= this.patience) this.go(this.level - 1, 10); else this.late = [];
    }
  }

  private go(level: number, hold: number): void { this.level = level; this.held = hold; this.late = []; this.calm = 0; }
}

/** Pixels of the finished picture: past the first a laptop gains nothing the eye can see, the second is for machines that struggle. */
export const PICTURE = { full: 2.2e6, small: 1.5e6 } as const;
/** Canvas pixels along one of the page's, for a screen that has `screen` of them there. */
export const sharpness = (width: number, height: number, screen: number, most: number): number => Math.min(screen, 1.5, Math.max(0.8, Math.sqrt(most / (width * height))));
