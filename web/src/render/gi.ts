import * as THREE from 'three';
import { DataTex, Pass, glsl, target, u, type Uniforms } from './gl';
import lightChunk from './glsl/light.glsl?raw';
import patchFs from './glsl/gipatch.frag.glsl?raw';
import gridFs from './glsl/gigrid.frag.glsl?raw';

export const GI_CELLS = [24, 7, 15] as const;
const PER_METRE = 2;
const MIN = [-5.75, 0.12, -3.5] as const;

export interface PatchFace { n: [number, number, number]; color: [number, number, number]; open?: (a: number, y: number) => number }

/** Radiosity on the room's shell, solved into a grid of L1 probes. Two cheap passes a bounce. */
export class ProbeGi {
  readonly sun = this.atlas();
  readonly flash = this.atlas();
  private readonly spare = this.atlas();
  private readonly radiosity = target(1024, 1, [{ filter: THREE.NearestFilter }]);
  private readonly patches = new DataTex(1024, 4);
  private count = 0;
  private readonly patchPass: Pass;
  private readonly gridPass: Pass;
  readonly skyL = u(new THREE.Color());

  constructor(shared: Uniforms, flashUniforms: Uniforms) {
    shared.uGiCells = u(new THREE.Vector3(...GI_CELLS));
    shared.uGiMin = u(new THREE.Vector3(...MIN));
    shared.uGiPerMetre = u(PER_METRE);
    const own = { uPatches: u(this.patches.texture), uRadiosity: u(this.radiosity.texture), uPatchCount: u(0), uLast: u<THREE.Texture | null>(null), uBounce: u(0), uSource: u(0), uSkyL: this.skyL };
    this.patchPass = new Pass('gi-patch', glsl(lightChunk, patchFs), { ...shared, ...flashUniforms, ...own });
    this.gridPass = new Pass('gi-grid', glsl(lightChunk, gridFs), { ...shared, ...own });
  }
  private atlas() {
    return target(GI_CELLS[0] * GI_CELLS[1], GI_CELLS[2] * 3, [{}]);
  }

  setShell(size: readonly [number, number, number], faces: PatchFace[]): void {
    const [w, h, d] = size, d4 = this.patches.data, W = 1024 * 4;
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
    this.count = i;
    this.patches.upload();
  }

  solve(r: THREE.WebGLRenderer, source: 'sun' | 'flash', bounces: number): void {
    const out = source === 'sun' ? this.sun : this.flash;
    const pu = this.patchPass.material.uniforms, gu = this.gridPass.material.uniforms;
    pu.uSource!.value = source === 'sun' ? 0 : 1;
    gu.uPatchCount!.value = this.count;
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
