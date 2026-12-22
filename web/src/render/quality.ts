/** Render scales on offer, each about a quarter fewer pixels than the one before. */
const SCALES = [1, 0.87, 0.75, 0.65, 0.56, 0.49, 0.42] as const;
/** Share of a frame's cost that does not shrink with the render scale: shadow maps, geometry and the passes at full output size. */
const FIXED = 0.3;

/** Picks the render scale that keeps frames inside the budget, and moves between scales seldom enough not to be seen. */
export class Governor {
  private level = 0;
  private held = 0;               // frames until the next change is allowed
  private late: boolean[] = [];
  private ceiling = 0;            // lowest level worth trying again for now
  private patience = 600;
  private calm = 0;
  private refresh = 1000 / 60;

  /** @param budget GPU milliseconds a frame may cost. */
  constructor(private readonly budget: number) {}

  get scale(): number { return SCALES[this.level]!; }

  /** Call once a frame. `gpu` is null where the browser has no timer; then only missed frames tell. */
  frame(interval: number, gpu: number | null): void {
    // Tab switches and loading are not slow drawing.
    if (interval > 250) { this.late = []; return; }
    if (this.held > 0) { this.held--; return; }
    if (gpu !== null) this.byCost(gpu); else this.byMisses(interval);
  }

  private byCost(gpu: number): void {
    const after = (l: number) => gpu * (FIXED + (1 - FIXED) * (SCALES[l]! / this.scale) ** 2);
    if (gpu > this.budget) {
      let l = this.level;
      while (l < SCALES.length - 1 && after(l) > this.budget * 0.92) l++;
      this.go(l, 40);
    } else if (this.level > 0 && after(this.level - 1) < this.budget * 0.85) { if (++this.calm > 90) this.go(this.level - 1, 40); }
    else this.calm = 0;
  }

  private byMisses(interval: number): void {
    this.late.push(interval > this.refresh * 1.4);
    if (this.late.length < 45) return;
    const misses = this.late.filter(Boolean).length / this.late.length;
    if (misses > 0.15 && this.level < SCALES.length - 1) {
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
