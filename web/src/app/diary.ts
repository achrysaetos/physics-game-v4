import type { WebGLRenderer } from 'three';
import type { FrameInput } from '../render/frame';

/** Pictures further apart than this are written down, ms. */
const LATE = 45;

/** `?diary`: writes to the console when a picture comes late, and when something breaks, somebody goes down, or anything is built or sent to the graphics card, so that a jolt can be laid at its door. */
export class Diary {
  private was = { panes: 0, pieces: 0, scars: 0, down: 0, programs: 0, textures: 0, shapes: 0 };
  private end = 0;

  constructor(private readonly three: WebGLRenderer) {}

  /** After a picture has been drawn. `begun` is when work on it began, `simulated` how long the simulation took for it, ms. */
  note(f: FrameInput, begun: number, simulated: number): void {
    const { info } = this.three, now = {
      panes: f.panes.filter((x, i) => i % 8 === 0 && x > 0).length, pieces: f.shards.length / 8, scars: f.scars?.length ?? 0, down: f.people.filter((p) => p.bones[1]! < 0.5).length,
      programs: info.programs?.length ?? 0, textures: info.memory.textures, shapes: info.memory.geometries,
    };
    const t = performance.now(), gap = this.end ? t - this.end : 0;
    const news = (Object.keys(now) as (keyof typeof now)[]).filter((k) => now[k] !== this.was[k]).map((k) => `${k} ${this.was[k]} to ${now[k]}`);
    if (gap > LATE || news.some((n) => !n.startsWith('shapes'))) console.info(`diary ${(t / 1000).toFixed(2)} s: ${gap.toFixed(0)} ms since the last picture, drawing ${(t - begun).toFixed(0)}, simulation ${simulated.toFixed(0)}${gap > LATE ? ', LATE' : ''}${news.length ? `; ${news.join(', ')}` : ''}`);
    this.was = now; this.end = t;
  }
}
