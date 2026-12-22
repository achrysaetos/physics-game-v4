import type { Moment } from '../sim/game';
import type { Move } from '../sim/protocol';
import { clamp } from './space';

/** Simulated seconds per second, from real time down to a hundredth. */
export const SPEEDS = [1, 0.5, 0.25, 0.1, 0.05, 0.02, 0.01] as const;
/** How much quicker time is wound with Shift, s before a held step key goes on by itself, and s between those steps. */
const QUICK = 5, WAIT = 0.35, AGAIN = 0.07;

/** Time in the player's hand: it runs, stands, goes a picture at a time, or is wound back and forth over the last ten seconds. */
export class Reins {
  private slowness = 0;
  held = false;
  /** The moment looked at, in base steps, while it is not simply the one where the world stands. */
  private at: number | null = null;
  private owed = 0;
  private due = 0;
  private stepping = 0;
  private winding = false;

  /** `step` is the length of a base step, `longest` the most time one picture may cover, both in simulated seconds. */
  constructor(private readonly step: number, private readonly longest: number) {}

  get rate(): number { return SPEEDS[this.slowness]!; }
  /** Base steps between two pictures at this speed. */
  private get gap(): number { return Math.max(1, Math.round(this.rate / 60 / this.step)); }

  /** False when the key has nothing to do with time. */
  press(key: string): boolean {
    if (key === 'Space') this.held = !this.held;
    else if (/^Digit[1-7]$/.test(key)) this.slowness = Number(key[5]) - 1;
    else if (key === 'Comma' || key === 'Period') {
      const way = key === 'Period' ? 1 : -1;
      if (this.held) { this.stepping += way; this.due = WAIT; } else this.slowness = clamp(this.slowness - way, 0, SPEEDS.length - 1);
    } else return false;
    return true;
  }

  /**
   * What the clock does for the next picture. `dt` is real seconds. When something is `done`, the story goes on from the moment on screen, and what
   * came after it is gone.
   */
  move(dt: number, now: Moment, down: ReadonlySet<string>, still: boolean, done: boolean): Move {
    const { gap } = this, wind = Number(down.has('ArrowRight')) - Number(down.has('ArrowLeft')), going = Number(down.has('Period')) - Number(down.has('Comma'));
    // Between two pictures that were shown while time ran, it stops at the nearer one.
    if (this.winding && !wind && this.at !== null) this.at = now.tick;
    this.winding = wind !== 0;
    let steps = this.stepping;
    this.stepping = 0;
    if (this.held && going) for (this.due -= dt; this.due <= 0; this.due += AGAIN) steps += going;
    const starts = done && !wind;
    if (starts) { this.at = null; steps = Math.max(0, steps); }

    if (wind) {
      const by = wind * dt * this.rate * (down.has('ShiftLeft') || down.has('ShiftRight') ? QUICK : 1) / this.step, from = this.at ?? now.tick;
      this.held = true;
      // Time waits for pictures that are not ready.
      if (Math.abs(from - now.tick) <= 3 * Math.abs(by) + gap) this.at = clamp(from + by, now.oldest, now.head);
    } else if (steps && this.held) {
      if (steps > 0 && (starts || now.tick >= now.head)) return this.run(gap);
      this.at = clamp((this.at ?? now.tick) + steps * gap, now.oldest, now.head);
    }
    if (this.held) {
      if (this.at !== null && this.at >= now.head && now.tick >= now.head) this.at = null;
      return this.at === null ? { run: 0 } : { look: this.at, spacing: gap };
    }
    if (still) return { run: 0 };
    this.owed += (dt * this.rate) / this.step;
    // A machine that cannot keep up gets slower time, never a longer and longer wait.
    const n = Math.min(Math.floor(this.owed), Math.ceil(this.longest / this.step));
    this.owed = Math.min(this.owed - n, 60);
    return this.run(n, this.owed);
  }

  private run(n: number, owed = 0): Move {
    this.at = null;
    this.owed = owed;
    return { run: n };
  }
}
