import type * as THREE from 'three';

/** How long pictures take from the first command to the last pixel, for one at a time. Works where timers lie: a chip that lowers its clock makes them read high. */
export class Pace {
  private readonly gl: WebGL2RenderingContext;
  private last = 0;
  private from: number | null = null;
  constructor(three: THREE.WebGLRenderer) { this.gl = three.getContext() as WebGL2RenderingContext; }

  /** Milliseconds; for one still under way, what it has taken so far if that is more. */
  get took(): number { return this.from === null ? this.last : Math.min(Math.max(this.last, performance.now() - this.from), 250); }

  /** To be called when a picture that was begun at `from` has been handed to the GPU. */
  watch(from: number): void {
    const gl = this.gl, sync = this.from === null ? gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0) : null;
    if (!sync) return;
    this.from = from; gl.flush();
    const look = () => {
      if (gl.isContextLost()) return;
      if (gl.getSyncParameter(sync, gl.SYNC_STATUS) !== gl.SIGNALED) { setTimeout(look, 1); return; }
      this.last = Math.min(performance.now() - from, 250); this.from = null; gl.deleteSync(sync);
    };
    setTimeout(look, 1);
  }
}

interface TimerExt { TIME_ELAPSED_EXT: number; GPU_DISJOINT_EXT: number }
interface Open { query: WebGLQuery; name: string; frame: number }

/** What the GPU spends on the parts of a frame, in milliseconds, smoothed over about ten frames. Answers come a few frames late. For development: asking costs time too. */
export class GpuClock {
  /** By section, and `frame` for all of them. Empty where the browser hides the timer. */
  readonly spent = new Map<string, number>();
  /** Asks the GPU. */
  split = false;
  /** Waits for the GPU at each mark instead of asking it. For software rendering, which has no timer. */
  blocking = false;
  private readonly gl: WebGL2RenderingContext;
  private readonly ext: TimerExt | null;
  private readonly idle: WebGLQuery[] = [];
  private readonly waiting: Open[] = [];
  private open: Open | null = null;
  private section = '';
  private since = 0;
  private frame = 0;
  private sums = new Map<number, number>();

  constructor(three: THREE.WebGLRenderer) {
    this.gl = three.getContext() as WebGL2RenderingContext;
    this.ext = this.gl.getExtension('EXT_disjoint_timer_query_webgl2') as TimerExt | null;
  }
  private get on(): boolean { return this.split || this.blocking; }
  begin(): void { if (!this.on) return; this.frame++; this.collect(); if (this.blocking) this.drain(); this.start('setup'); }
  /** Everything drawn from here on belongs to `name`. */
  mark(name: string): void { if (this.on) { this.stop(); this.start(name); } }
  end(): void { if (this.on) this.stop(); }

  private start(name: string): void {
    this.section = name;
    if (this.blocking) { this.since = performance.now(); return; }
    if (!this.ext) return;
    const query = this.idle.pop() ?? this.gl.createQuery();
    if (!query) return;
    this.gl.beginQuery(this.ext.TIME_ELAPSED_EXT, query);
    this.open = { query, name, frame: this.frame };
  }
  /** Returns once the GPU has done all it was told. */
  drain(): void {
    const gl = this.gl;
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    if (gl.getError()) { gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.FLOAT, new Float32Array(4)); gl.getError(); }
    gl.finish();
  }
  private stop(): void {
    if (this.blocking) {
      this.drain();
      const ms = performance.now() - this.since;
      this.note(this.section, ms); this.sum(this.frame, ms);
      return;
    }
    if (!this.open) return;
    this.gl.endQuery(this.ext!.TIME_ELAPSED_EXT);
    this.waiting.push(this.open); this.open = null;
  }
  private collect(): void {
    if (this.blocking) { this.flush(this.frame); return; }
    if (!this.ext) return;
    const gl = this.gl, broken = gl.getParameter(this.ext.GPU_DISJOINT_EXT) as boolean;
    while (this.waiting.length) {
      const q = this.waiting[0]!;
      if (!(gl.getQueryParameter(q.query, gl.QUERY_RESULT_AVAILABLE) as boolean)) break;
      const ms = (gl.getQueryParameter(q.query, gl.QUERY_RESULT) as number) / 1e6;
      this.waiting.shift(); this.idle.push(q.query);
      if (broken) { this.sums.clear(); continue; }
      this.note(q.name, ms);
      this.sum(q.frame, ms);
      if (this.waiting[0]?.frame !== q.frame) this.flush(q.frame + 1);
    }
  }
  private sum(frame: number, ms: number): void { this.sums.set(frame, (this.sums.get(frame) ?? 0) + ms); }
  private flush(before: number): void { for (const [f, ms] of this.sums) if (f < before) { this.note('frame', ms); this.sums.delete(f); } }
  private note(name: string, ms: number): void { const was = this.spent.get(name); this.spent.set(name, was === undefined ? ms : was + (ms - was) * 0.1); }
}
