import * as THREE from 'three';

/** Pictures one order may serve, and how far the eye may move meanwhile, m. Neighbours that swap places in between cannot be told apart. */
const LASTS = 12, STRAYS = 0.1;

/** Which of many small see-through things to draw first. Thousands of them lie still most of the time, so an order is kept for a while. */
export class FarFirst {
  /** Rows, the farthest first. Only the first `count` hold. */
  order = new Uint32Array(0);
  count = 0;
  private keys = new Float64Array(0);
  private was = new Uint32Array(0);
  private readonly eye = new THREE.Vector3(Infinity, 0, 0);
  private age = 0;

  /** `picks` holds the rows to draw in its first `n` places, and the place of a row starts at its number `x`. */
  sort(picks: Uint32Array, n: number, data: Float32Array, stride: number, x: number, cam: THREE.Vector3): void {
    let same = n === this.count && ++this.age < LASTS && cam.distanceTo(this.eye) < STRAYS;
    for (let k = 0; same && k < n; k++) same = this.was[k] === picks[k];
    if (same) return;
    if (this.keys.length < n) { this.keys = new Float64Array(n * 2); this.order = new Uint32Array(n * 2); this.was = new Uint32Array(n * 2); }
    for (let k = 0; k < n; k++) this.was[k] = picks[k]!;
    const keys = this.keys.subarray(0, n);
    for (let k = 0; k < n; k++) {
      const o = picks[k]! * stride + x, dx = data[o]! - cam.x, dy = data[o + 1]! - cam.y, dz = data[o + 2]! - cam.z;
      // The row rides in the low bits, so that plain numbers can be sorted.
      keys[k] = Math.floor((dx * dx + dy * dy + dz * dz) * 4096) * 2 ** 20 + picks[k]!;
    }
    keys.sort();
    for (let k = 0; k < n; k++) this.order[k] = keys[n - 1 - k]! % 2 ** 20;
    this.count = n; this.age = 0; this.eye.copy(cam);
  }
}

/** Sends the first `length` numbers of an attribute. */
export function send(a: THREE.BufferAttribute, length: number): void { a.clearUpdateRanges(); a.addUpdateRange(0, length); a.needsUpdate = true; }
