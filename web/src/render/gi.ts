import * as THREE from 'three';
import { DataTex, Pass, glsl, target, u, type Uniforms } from './gl';
import lightChunk from './glsl/light.glsl?raw';
import patchFs from './glsl/gipatch.frag.glsl?raw';
import gridFs from './glsl/gigrid.frag.glsl?raw';
import seenFs from './glsl/giseen.frag.glsl?raw';
import type { RoomSpec } from './frame';
import type { LightGrid } from './skylight';

export const GI_CELLS = [24, 7, 15] as const;
const PER_METRE = 2;
const MIN = [-5.75, 0.12, -3.5] as const;
const PATCHES = 1024, SLABS = 16;
/** Diffuse colour of the flat things inside the room, for bounced light only. */
const HUE: Record<string, [number, number, number]> = { drywall: [0.52, 0.49, 0.44], pine: [0.5, 0.36, 0.2], plywood: [0.5, 0.36, 0.22], concrete: [0.36, 0.34, 0.31], mineral_wool: [0.4, 0.32, 0.12] };

export interface PatchFace { n: [number, number, number]; color: [number, number, number]; open?: (a: number, y: number) => number }

/** Radiosity on the room's shell, solved into a grid of L1 probes. Two cheap passes a bounce. */
export class ProbeGi {
  private readonly sun = this.atlas();
  readonly flash = this.atlas();
  private readonly spare = this.atlas();
  private readonly radiosity = target(PATCHES, 1, [{ filter: THREE.NearestFilter }]);
  private readonly patches = new DataTex(PATCHES, 4);
  private readonly seen = target(PATCHES, GI_CELLS[0] * GI_CELLS[1] * GI_CELLS[2], [{ type: THREE.UnsignedByteType, format: THREE.RedFormat, filter: THREE.NearestFilter }]);
  private readonly slabs = { lo: u(Array.from({ length: SLABS }, () => new THREE.Vector4())), hi: u(Array.from({ length: SLABS }, () => new THREE.Vector4())) };
  private readonly wall = u(new THREE.Vector4());
  private baked: Float32Array | null = null;
  /** The grid of a place beside the shop. Its rows lie under the room's in the atlas of the still light. */
  private beside: LightGrid | null = null;
  private bakedTex = bakedAtlas(GI_CELLS[0] * GI_CELLS[1], GI_CELLS[2] * 3);
  private count = 0;
  private stale = true;
  private readonly seenPass: Pass;
  private readonly patchPass: Pass;
  private readonly gridPass: Pass;
  readonly skyL = u(new THREE.Color());

  constructor(shared: Uniforms, flashUniforms: Uniforms) {
    shared.uGiCells = u(new THREE.Vector3(...GI_CELLS));
    shared.uGiMin = u(new THREE.Vector3(...MIN));
    shared.uGiPerMetre = u(PER_METRE);
    shared.uGiWall = this.wall;
    const own = { uPatches: u(this.patches.texture), uRadiosity: u(this.radiosity.texture), uPatchCount: u(0), uLast: u<THREE.Texture | null>(null), uBounce: u(0), uSource: u(0), uSkyL: this.skyL, uSeen: u(this.seen.texture), uSlabLo: this.slabs.lo, uSlabHi: this.slabs.hi, uSlabs: u(0) };
    this.seenPass = new Pass('gi-seen', glsl(lightChunk, seenFs), { ...shared, ...own });
    this.patchPass = new Pass('gi-patch', glsl(lightChunk, patchFs), { ...shared, ...flashUniforms, ...own });
    this.gridPass = new Pass('gi-grid', glsl(lightChunk, gridFs), { ...shared, ...own });
  }
  private atlas() {
    return target(GI_CELLS[0] * GI_CELLS[1], GI_CELLS[2] * 3, [{}]);
  }

  /** The room's faces, and the broad flat things standing in it, which both block light and pass it on. */
  setShell(room: RoomSpec, faces: PatchFace[]): void {
    const [w, h, d] = room.size, d4 = this.patches.data, W = PATCHES * 4;
    let i = 0;
    for (const f of faces) {
      const axis = f.n[1] !== 0 ? 1 : f.n[0] !== 0 ? 0 : 2;
      const lu = axis === 0 ? d : w, lv = axis === 1 ? d : h;
      const nu = Math.round(lu / 0.75), nv = Math.max(4, Math.round(lv / 0.75));
      for (let b = 0; b < nv; b++) for (let a = 0; a < nu; a++) {
        const pu = ((a + 0.5) / nu - 0.5) * lu, pv = axis === 1 ? ((b + 0.5) / nv - 0.5) * lv : ((b + 0.5) / nv) * lv;
        const p = axis === 0 ? [(-f.n[0] * w) / 2, pv, pu] : axis === 1 ? [pu, f.n[1] > 0 ? 0 : h, pv] : [pu, pv, (-f.n[2] * d) / 2];
        d4.set([p[0]!, p[1]!, p[2]!, (lu / nu) * (lv / nv)], i * 4);
        d4.set([...f.n, f.open?.(pu, pv) ?? 0], W + i * 4);
        d4.set([...f.color, 0], 2 * W + i * 4);
        d4.set([lu / nu / 2, lv / nv / 2, 0, 0], 3 * W + i * 4);
        i++;
      }
    }
    let slabs = 0;
    const wall = new THREE.Box3();
    for (const o of room.solids) {
      const box = new THREE.Box3(), at = new THREE.Vector3(...(o.pos ?? [0, 0, 0])), turn = new THREE.Quaternion(...(o.quat ?? [0, 0, 0, 1]));
      for (const q of o.shape === 'box' ? corners(o.size!) : o.points!) box.expandByPoint(new THREE.Vector3(...q).applyQuaternion(turn).add(at));
      const c = box.getCenter(new THREE.Vector3()), e = box.getSize(new THREE.Vector3()), big = [e.x, e.y, e.z].sort((a, b) => b - a);
      const inside = Math.abs(c.x) < w / 2 - 0.05 && Math.abs(c.z) < d / 2 - 0.05 && c.y > 0.05 && c.y < h - 0.1;
      if (!inside || big[0]! < 0.75 || big[1]! < 0.31 || slabs >= SLABS) continue;
      this.slabs.lo.value[slabs]!.set(box.min.x, box.min.y, box.min.z, 0); this.slabs.hi.value[slabs++]!.set(box.max.x, box.max.y, box.max.z, 0);
      if (o.cut === 'partition' && o.mat === 'drywall') wall.union(box);
      for (const axis of [0, 1, 2]) {
        const [ua, va] = [(axis + 1) % 3, (axis + 2) % 3], lu = e.getComponent(ua), lv = e.getComponent(va);
        if (lu * lv < 0.24) continue;
        const nu = Math.max(1, Math.round(lu / 0.75)), nv = Math.max(1, Math.round(lv / 0.75));
        for (const side of [-1, 1]) for (let b = 0; b < nv; b++) for (let a = 0; a < nu && i < PATCHES; a++) {
          const p = c.clone().setComponent(axis, side > 0 ? box.max.getComponent(axis) : box.min.getComponent(axis));
          p.setComponent(ua, box.min.getComponent(ua) + ((a + 0.5) / nu) * lu); p.setComponent(va, box.min.getComponent(va) + ((b + 0.5) / nv) * lv);
          // The patch shader spreads its samples along world x for level faces and along the horizontal for upright ones.
          const across = axis === 1 ? va === 0 : ua !== 1;
          d4.set([p.x, p.y, p.z, (lu / nu) * (lv / nv)], i * 4);
          d4.set([axis === 0 ? side : 0, axis === 1 ? side : 0, axis === 2 ? side : 0, 0], W + i * 4);
          d4.set([...(HUE[o.mat] ?? [0.4, 0.38, 0.35]), 0], 2 * W + i * 4);
          d4.set(across ? [lu / nu / 2, lv / nv / 2, 0, 0] : [lv / nv / 2, lu / nu / 2, 0, 0], 3 * W + i * 4);
          i++;
        }
      }
    }
    this.count = i;
    (this.seenPass.material.uniforms.uSlabs!.value as number) = slabs;
    this.wall.value.set(wall.isEmpty() ? 1e3 : (wall.min.x + wall.max.x) / 2, wall.min.z, 0, 0);
    this.stale = true;
    this.patches.upload();
  }

  /** Baked irradiance in kilolux, nine coefficients a colour a probe, x fastest: see assets/room/README.md. */
  setBaked(coefficients: Float32Array | null): void { this.baked = coefficients; }
  setBeside(light: LightGrid | null): void {
    this.beside = light;
    if (!light) return;
    const [nx, ny, nz] = light.cells;
    this.bakedTex.dispose(); this.bakedTex = bakedAtlas(Math.max(GI_CELLS[0] * GI_CELLS[1], nx * ny), (GI_CELLS[2] + nz) * 3);
  }
  get isBaked(): boolean { return this.baked !== null; }
  private expose(exposure: number): void {
    const d = this.bakedTex.image.data as Uint16Array, width = this.bakedTex.image.width as number, half = THREE.DataUtils.toHalfFloat, k = 1000 * exposure;
    const lay = (c: Float32Array, [nx, ny, nz]: readonly [number, number, number], row: number) => { for (let z = 0; z < nz; z++) for (let y = 0; y < ny; y++) for (let x = 0; x < nx; x++) for (let b = 0; b < 3; b++) {
      const at = (((z * ny + y) * nx + x) * 9) * 3 + b, o = ((row + z + b * nz) * width + y * nx + x) * 4;
      d[o] = half((c[at]! / Math.PI) * k);
      for (let j = 1; j < 4; j++) d[o + j] = half(((c[at + j * 3]! * 1.5) / Math.PI) * k);
    } };
    lay(this.baked!, GI_CELLS, 0);
    if (this.beside) lay(this.beside.grid, this.beside.cells, GI_CELLS[2] * 3);
    this.bakedTex.needsUpdate = true;
  }

  /** Brings the still light of sun and sky up to date and returns the atlas that holds it. */
  still(r: THREE.WebGLRenderer, exposure: number): THREE.Texture {
    if (this.baked) { this.expose(exposure); return this.bakedTex; }
    this.solve(r, 'sun', 4);
    return this.sun.texture;
  }

  solve(r: THREE.WebGLRenderer, source: 'sun' | 'flash', bounces: number): void {
    const out = source === 'sun' ? this.sun : this.flash;
    const pu = this.patchPass.material.uniforms, gu = this.gridPass.material.uniforms;
    pu.uSource!.value = source === 'sun' ? 0 : 1;
    gu.uPatchCount!.value = this.count;
    if (this.stale) { this.seenPass.run(r, this.seen); this.stale = false; }
    let from = this.spare, to = out;
    for (let b = 0; b < bounces; b++) {
      pu.uBounce!.value = b;
      pu.uLast!.value = b ? from.texture : null;
      this.patchPass.run(r, this.radiosity);
      to = (bounces - b) % 2 === 1 ? out : this.spare;
      this.gridPass.run(r, to);
      from = to;
    }
  }
}
function bakedAtlas(width: number, height: number): THREE.DataTexture {
  const t = new THREE.DataTexture(new Uint16Array(width * height * 4), width, height, THREE.RGBAFormat, THREE.HalfFloatType);
  t.minFilter = t.magFilter = THREE.LinearFilter;
  return t;
}
const corners = (s: readonly [number, number, number]): [number, number, number][] => [0, 1, 2, 3, 4, 5, 6, 7].map((k) => [(k & 1 ? 0.5 : -0.5) * s[0], (k & 2 ? 0.5 : -0.5) * s[1], (k & 4 ? 0.5 : -0.5) * s[2]]);
