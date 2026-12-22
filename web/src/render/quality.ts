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

/** Picks the finest tier that keeps up with the screen, and moves between tiers seldom enough not to be seen. */
export class Governor {
  private level = 0;
  private held = 0;               // frames until the next change is allowed
  private seen = 0;
  private late = 0;
  private took = 0;
  private calm = 0;               // frames with next to none late
  private failed = -1;            // the level that last proved too fine
  private patience = 600;         // frames of calm before it is tried again

  /** @param budget milliseconds from one picture to the next. */
  constructor(private readonly budget: number) {}

  get tier(): Tier { return TIERS[this.level]!; }
  /** The picture itself is too large for this machine, however few of its pixels are shaded. */
  get strained(): boolean { return this.level >= 4; }

  /** Starts from a measurement: `time` draws in the current tier and says how many milliseconds a picture takes when they follow each other. */
  try(time: () => number): void {
    // The coarsest first, so that a slow machine does not wait long for its answer.
    this.level = TIERS.length - 1;
    for (let k = 0; k < 4; k++) {
      const next = this.fitting(time(), 0.8);
      if (k && next >= this.level) { this.level = next; return; }
      if (next === this.level) return;
      this.level = next;
    }
  }

  /** Call once a frame, with the time since the last one and how long a picture took from its first command to its last pixel. */
  frame(interval: number, took: number): void {
    // Tab switches and loading are not slow drawing.
    if (interval > 250) { this.seen = this.late = 0; return; }
    if (this.held > 0) { this.held--; return; }
    this.seen++; this.took += (Math.min(took, this.budget * 2) - this.took) / Math.min(this.seen, 30);
    // A picture that was soon done is not why the next one came late.
    if (interval > this.budget * 1.4 && took > this.budget * 0.9) this.late++;
    if (this.seen >= 45 && this.late > 0.15 * this.seen && this.level < TIERS.length - 1) {
      if (this.level <= this.failed) this.patience = Math.min(this.patience * 2, 7200);
      this.failed = this.level; this.go(this.level + 1);
      return;
    }
    if (this.seen < 90) return;
    this.calm = this.late <= 2 ? this.calm + this.seen : 0; this.seen = this.late = 0;
    const easy = this.level - 1 > this.failed && this.fitting(this.took, 0.9) < this.level;
    if (this.level > 0 && this.calm >= (easy ? 90 : this.patience)) this.go(this.level - 1);
  }

  /** The finest level that would take at most `share` of the budget, when the current one takes `ms`. */
  private fitting(ms: number, share: number): number {
    const l = TIERS.findIndex((t) => (ms * t.work) / this.tier.work <= this.budget * share);
    return l < 0 ? TIERS.length - 1 : l;
  }
  private go(level: number): void { this.level = level; this.held = 20; this.seen = this.late = this.calm = 0; }
}

/** Pixels of the finished picture: past the first a laptop gains nothing the eye can see, the second is for machines that struggle. */
export const PICTURE = { full: 2.2e6, small: 1.5e6 } as const;
/** Canvas pixels along one of the page's, for a screen that has `screen` of them there. */
export const sharpness = (width: number, height: number, screen: number, most: number): number => Math.min(screen, 1.5, Math.max(0.8, Math.sqrt(most / (width * height))));
