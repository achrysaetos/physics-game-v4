import type * as THREE from 'three';

/** Development read-out in the page's corner. Off unless `options.perf` asks for it. */
export class Meter {
  private box: HTMLElement | null = null;
  private last = 0;
  private times: number[] = [];

  show(r: THREE.WebGLRenderer, w: number, h: number, spent: ReadonlyMap<string, number>): void {
    const now = performance.now();
    if (this.last) this.times.push(now - this.last);
    this.last = now;
    if (this.times.length > 60) this.times.shift();
    if (!this.box) {
      this.box = document.createElement('pre');
      this.box.style.cssText = 'position:fixed;left:8px;top:8px;margin:0;font:11px ui-monospace,monospace;color:#fff;background:#0009;padding:6px 8px;pointer-events:none';
      document.body.append(this.box);
    }
    const s = [...this.times].sort((a, b) => a - b), at = (q: number) => (s[Math.floor((s.length - 1) * q)] ?? 0).toFixed(1);
    const i = r.info;
    this.box.textContent = `${w}x${h}\n${at(0.5)} ms median, ${at(0.95)} ms worst 5%\n${i.render.calls} draws, ${(i.render.triangles / 1000).toFixed(0)}k triangles\n${i.memory.textures} textures, ${i.programs?.length ?? 0} programs${[...spent].map(([k, ms]) => `\n${ms.toFixed(2).padStart(6)} ms  ${k}`).join('')}`;
  }
  hide(): void { this.box?.remove(); this.box = null; this.last = 0; this.times = []; }
}
