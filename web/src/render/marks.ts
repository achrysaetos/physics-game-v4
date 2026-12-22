import * as THREE from 'three';
import { DataTex, u, type Uniforms } from './gl';
import { MARK, PERSON_MARK_BASE, STRIDE, type ScarView, type Vec3 } from './frame';

/** Cells in which marks are looked up: where they begin, how many, how many to a metre. */
interface MarkCells { min: Vec3; n: Vec3; perMetre: number }
const ROOM: MarkCells = { min: [-6.5, -0.25, -4.25], n: [52, 15, 34], perMetre: 4 };
/** For the places round the shop, whose corner is only known once they are loaded. */
export const STREET_CELLS: MarkCells = { min: [0, 0, 0], n: [104, 28, 74], perMetre: 2 };
const MAX_PER_CELL = 255;
/** The outline of a scar, taken out of the flat face it was made in. Never in `marks` itself. */
const CUT = 9;

/** Uploads permanent damage: a world grid for the room, one run per loose body. */
export class MarkTable {
  private readonly tex = new DataTex(1024, 2);
  private readonly grid: Uint32Array;
  private readonly gridTex: THREE.DataTexture;
  private last = new Float32Array(0);
  private lastScars: readonly ScarView[] = [];
  private bodyRuns = new Map<number, number>();
  /** Different whenever something that lets light through the room is different. */
  holes = 0;
  readonly uniforms: Uniforms;

  constructor(private readonly cells = ROOM) {
    const { min, n, perMetre } = cells;
    this.grid = new Uint32Array(n[0] * n[2] * n[1]);
    this.gridTex = new THREE.DataTexture(this.grid, n[0] * n[2], n[1], THREE.RedIntegerFormat, THREE.UnsignedIntType);
    this.uniforms = { uMarks: u<THREE.Texture>(this.tex.texture), uMarkGrid: u<THREE.Texture>(this.gridTex), uMarkGridInfo: u(new THREE.Vector4(...n, perMetre)), uMarkGridMin: u(new THREE.Vector3(...min)) };
    this.gridTex.internalFormat = 'R32UI';
    this.gridTex.minFilter = this.gridTex.magFilter = THREE.NearestFilter;
    this.gridTex.needsUpdate = true;
  }

  /** Moves the cells, before anything has been marked. */
  place(corner: THREE.Vector3): void { (this.uniforms.uMarkGridMin!.value as THREE.Vector3).copy(corner); this.last = new Float32Array(1); }

  /** offset * 64 + count for a loose body, 0 when it has no marks. */
  run(body: number): number { return this.bodyRuns.get(body) ?? 0; }

  update(given: Float32Array, scars: readonly ScarView[] = []): void {
    if (given.length === this.last.length && given.every((v, i) => v === this.last[i]) && scars.length === this.lastScars.length && scars.every((v, i) => v === this.lastScars[i])) return;
    this.last = given.slice(); this.lastScars = scars.slice();
    const { n: N, perMetre: PER_METRE } = this.cells, MIN = (this.uniforms.uMarkGridMin!.value as THREE.Vector3).toArray();
    const S = STRIDE.marks, points: number[] = [], cuts: number[] = [];
    for (const s of scars) for (const face of [s, ...(s.back ? [s.back] : [])]) {
      if (!face.cut.length) continue;
      let reach = 0;
      for (let i = 0; i < face.cut.length; i += 2) reach = Math.max(reach, Math.hypot(face.cut[i]!, face.cut[i + 1]!));
      cuts.push(CUT, s.body, ...face.frame.slice(0, 3), ...face.frame.slice(9, 12), ...face.frame.slice(3, 6), reach, face.cut.length / 2, points.length / 4);
      points.push(...face.cut); while (points.length % 4) points.push(0);
    }
    while (points.length % 16) points.push(0);
    const marks = new Float32Array(given.length + cuts.length), count = marks.length / S;
    marks.set(given); marks.set(cuts, given.length);
    const cells = new Map<number, number[]>(), bodies = new Map<number, number[]>();
    let holes = 0;
    for (let i = 0; i < count; i++) {
      const o = i * S, kind = marks[o]!, body = marks[o + 1]!;
      if (kind === CUT) for (let k = 0; k < S; k++) holes = (Math.imul(holes, 31) + Math.round(marks[o + k]! * 1e5)) | 0;
      if (body >= PERSON_MARK_BASE) continue;
      if (body >= 0) { push(bodies, body, i); continue; }
      const size = marks[o + 11]!, reach = size * (kind === CUT ? 1 : kind === MARK.blood ? 1.6 : kind === MARK.rub ? 2 : 4) + 0.004;
      const lo = [0, 0, 0], hi = [0, 0, 0];
      for (let a = 0; a < 3; a++) {
        lo[a] = Math.max(0, Math.floor((marks[o + 2 + a]! - reach - MIN[a]!) * PER_METRE));
        hi[a] = Math.min(N[a]! - 1, Math.floor((marks[o + 2 + a]! + reach - MIN[a]!) * PER_METRE));
      }
      for (let y = lo[1]!; y <= hi[1]!; y++) for (let z = lo[2]!; z <= hi[2]!; z++) for (let x = lo[0]!; x <= hi[0]!; x++)
        push(cells, x + z * N[0] + y * N[0] * N[2], i);
    }
    this.grid.fill(0);
    this.bodyRuns.clear();
    let at = points.length / 16;
    const total = [...cells.values(), ...bodies.values()].reduce((n, l) => n + Math.min(l.length, MAX_PER_CELL), 0);
    if (this.tex.ensure((total + at) * 4)) this.uniforms.uMarks!.value = this.tex.texture;
    const d = this.tex.data;
    d.set(points);
    const write = (list: number[], max: number): number => {
      const start = at;
      for (const i of list.slice(-max)) {
        const o = i * S, q = at * 16;
        d[q] = marks[o + 2]!; d[q + 1] = marks[o + 3]!; d[q + 2] = marks[o + 4]!; d[q + 3] = marks[o]!;
        d[q + 4] = marks[o + 5]!; d[q + 5] = marks[o + 6]!; d[q + 6] = marks[o + 7]!; d[q + 7] = marks[o + 11]!;
        d[q + 8] = marks[o + 8]!; d[q + 9] = marks[o + 9]!; d[q + 10] = marks[o + 10]!; d[q + 11] = marks[o + 12]!;
        d[q + 12] = marks[o + 13]!;
        at++;
      }
      return start;
    };
    for (const [c, list] of cells) this.grid[c] = ((write(list, MAX_PER_CELL) << 8) | Math.min(list.length, MAX_PER_CELL)) >>> 0;
    for (const [b, list] of bodies) this.bodyRuns.set(b, write(list, 63) * 64 + Math.min(list.length, 63));
    this.tex.upload();
    this.gridTex.needsUpdate = true;
    this.holes = holes;
  }
}
function push(m: Map<number, number[]>, k: number, v: number): void { const l = m.get(k); if (l) l.push(v); else m.set(k, [v]); }
