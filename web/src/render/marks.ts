import * as THREE from 'three';
import { DataTex, u, type Uniforms } from './gl';
import { MARK, PERSON_MARK_BASE, STRIDE, type ScarView, type Vec3 } from './frame';

/** Cells in which marks are looked up: where they begin, how many, how many to a metre. */
interface MarkCells { min: Vec3; n: Vec3; perMetre: number }
const ROOM: MarkCells = { min: [-6.5, -0.25, -4.25], n: [52, 15, 34], perMetre: 4 };
/** For the places round the shop, whose corner is only known once they are loaded. */
export const STREET_CELLS: MarkCells = { min: [0, 0, 0], n: [104, 28, 74], perMetre: 2 };
const MAX_PER_CELL = 255;
/** The outline of a scar, taken out of the flat face it was made in, and the powder round it. Never in `marks` itself. */
const CUT = 9;
/** Texels of a scar's own row: what its inside is made of. */
const CORE = 4;
/** Powder is thrown and falls this far past the rim, m. */
const POWDER = 0.11;

/** One mark ready for the shader: four texels, and where it counts. */
interface Entry { body: number; at: readonly [number, number, number]; reach: number; texels: number[] }

/** Radii at even steps of angle, when that is how the outline was made. Such an outline is looked up in one step. */
function polar(p: Float32Array): number[] | null {
  const n = p.length / 2, out: number[] = [];
  for (let i = 0; i < n; i++) {
    const x = p[i * 2]!, y = p[i * 2 + 1]!, t = (2 * Math.PI * i) / n, r = Math.hypot(x, y);
    if (Math.abs(x * Math.sin(t) - y * Math.cos(t)) > 1e-5 || x * Math.cos(t) + y * Math.sin(t) < 0) return null;
    out.push(r);
  }
  return n >= 12 ? out : null;
}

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

  /** Where the row of a scar's inside starts, in texels, counted from 1. */
  core(scar: number): number { return scar * CORE + 1; }

  /** offset * 64 + count for a loose body, 0 when it has no marks. */
  run(body: number): number { return this.bodyRuns.get(body) ?? 0; }

  /** `drawn` gives the frame of a scar's cut as it sits on the drawn face. */
  update(given: Float32Array, scars: readonly ScarView[], drawn: (s: ScarView, cut: number) => Float32Array): void {
    if (given.length === this.last.length && given.every((v, i) => v === this.last[i]) && scars.length === this.lastScars.length && scars.every((v, i) => v === this.lastScars[i])) return;
    this.last = given.slice(); this.lastScars = scars.slice();
    const { n: N, perMetre: PER_METRE } = this.cells, MIN = (this.uniforms.uMarkGridMin!.value as THREE.Vector3).toArray();
    const S = STRIDE.marks, fixed: number[] = [], entries: Entry[] = [];
    let holes = 0;
    for (const [i, s] of scars.entries()) {
      const c = s.core, coats = c.strata.length / 2, coat = (k: number, at: 0 | 1) => (k < coats ? c.strata[k * 2 + at]! : at ? 9 : (c.strata[coats * 2 - 2] ?? s.material));
      fixed.push(c.seed, c.radius, c.pit, c.lead, c.powder, i, coats, s.material, ...[0, 1, 2, 3].map((k) => coat(k, 0)), ...[0, 1, 2, 3].map((k) => coat(k, 1)));
    }
    for (const s of scars) s.cuts.forEach((k, i) => {
      if (!k.outline.length) return;
      const F = drawn(s, i), p = k.outline, round = polar(p), at = [F[0]!, F[1]!, F[2]!] as const;
      let size = 0;
      for (let j = 0; j < p.length; j += 2) size = Math.max(size, Math.hypot(p[j]!, p[j + 1]!));
      // Powder leaves by the way in. What the bullet threw out at the back is the room's to keep.
      const powder = s.core.powder * (i === 0 ? 1 : 0.4), first = fixed.length / 4;
      entries.push({ body: s.body, at, reach: size + (powder > 0.02 ? Math.min(POWDER, 5 * size) : 0), texels: [...at, CUT + Math.min(s.core.radius, 0.99), F[9]!, F[10]!, F[11]!, size, F[3]!, F[4]!, F[5]!, round ? -round.length : p.length / 2, first, s.core.strata[0]! + Math.min(powder, 0.99) * 0.99, k.deep, s.core.ragged] });
      fixed.push(...(round ?? p)); while (fixed.length % 4) fixed.push(0);
      for (const v of [...at, size, first]) holes = (Math.imul(holes, 31) + Math.round(v * 1e5)) | 0;
    });
    for (let o = 0; o < given.length; o += S) {
      const g = (k: number) => given[o + k]!, kind = g(0), size = g(11);
      if (g(1) >= PERSON_MARK_BASE) continue;
      entries.push({ body: g(1), at: [g(2), g(3), g(4)], reach: size * (kind === MARK.blood ? 1.6 : kind === MARK.rub ? 2 : 4), texels: [g(2), g(3), g(4), kind, g(5), g(6), g(7), size, g(8), g(9), g(10), g(12), g(13), 0, 0, 0] });
    }
    while (fixed.length % 16) fixed.push(0);
    const cells = new Map<number, number[]>(), bodies = new Map<number, number[]>();
    entries.forEach((e, i) => {
      if (e.body >= 0) { push(bodies, e.body, i); return; }
      const lo = [0, 0, 0], hi = [0, 0, 0], reach = e.reach + 0.004;
      for (let a = 0; a < 3; a++) {
        lo[a] = Math.max(0, Math.floor((e.at[a]! - reach - MIN[a]!) * PER_METRE));
        hi[a] = Math.min(N[a]! - 1, Math.floor((e.at[a]! + reach - MIN[a]!) * PER_METRE));
      }
      for (let y = lo[1]!; y <= hi[1]!; y++) for (let z = lo[2]!; z <= hi[2]!; z++) for (let x = lo[0]!; x <= hi[0]!; x++)
        push(cells, x + z * N[0] + y * N[0] * N[2], i);
    });
    this.grid.fill(0);
    this.bodyRuns.clear();
    let at = fixed.length / 16;
    const total = [...cells.values(), ...bodies.values()].reduce((n, l) => n + Math.min(l.length, MAX_PER_CELL), 0);
    if (this.tex.ensure((total + at) * 4)) this.uniforms.uMarks!.value = this.tex.texture;
    const d = this.tex.data;
    d.set(fixed);
    const write = (list: number[], max: number): number => {
      const start = at;
      for (const i of list.slice(-max)) d.set(entries[i]!.texels, at++ * 16);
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
