import * as THREE from 'three';
import type { Area } from '../world/area';
import { STRIDE, type FrameInput } from './frame';
import { glsl, type Uniforms } from './gl';
import holdChunk from './glsl/hold.glsl?raw';
import lightChunk from './glsl/light.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import paneFs from './glsl/streetpane.frag.glsl?raw';
import paneVs from './glsl/streetpane.vert.glsl?raw';

/** All windows of the places round the shop, whole, cracked or gone, in one draw. */
export class StreetPanes {
  readonly mesh: THREE.Mesh;
  private readonly geometry = new THREE.InstancedBufferGeometry();
  private first = 0;
  private count = 0;

  constructor(uniforms: Uniforms) {
    this.geometry.setAttribute('position', new THREE.Float32BufferAttribute([0, 0, 0, 1, 0, 0, 2, 0, 0, 3, 0, 0], 3)); this.geometry.setIndex([0, 1, 2, 0, 2, 3]);
    this.mesh = new THREE.Mesh(this.geometry, new THREE.RawShaderMaterial({
      name: 'street-pane', glslVersion: THREE.GLSL3, depthTest: false, depthWrite: false, uniforms, side: THREE.DoubleSide,
      blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
      vertexShader: glsl(paneVs), fragmentShader: glsl(lightChunk, probesChunk, holdChunk, paneFs),
    }));
    this.mesh.frustumCulled = false; this.geometry.instanceCount = 0;
  }

  /** The panes of the areas follow the shop's own `first` in every frame. */
  load(areas: readonly Area[], first: number): void {
    const panes = areas.flatMap((a) => a.panes); this.first = first; this.count = panes.length;
    const put = (name: string, size: number, of: (p: Area['panes'][number], i: number) => readonly number[]) => this.geometry.setAttribute(name, new THREE.InstancedBufferAttribute(new Float32Array(panes.flatMap((p, i) => [...of(p, i)])), size));
    const corners = (p: Area['panes'][number]) => p.corners ?? [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]].map(([x, y]) => [x! * p.size[0], y! * p.size[1]] as const);
    put('aPos', 3, (p) => p.pos); put('aQuat', 4, (p) => p.quat); put('aState', 4, () => [0, 0, 0, 0]);
    put('aFirst', 4, (p) => corners(p).slice(0, 2).flat()); put('aLast', 4, (p) => corners(p).slice(2, 4).flat());
    put('aKind', 3, (p, i) => [Math.abs(Math.sin(i * 12.9898) * 43758.5453) % 1, p.mat.includes('tempered') ? 1 : 0, p.look === 'house_glass' ? 1 : 0.3]);
    this.geometry.instanceCount = this.count; this.mesh.visible = this.count > 0;
  }

  update(f: FrameInput): void {
    const a = this.geometry.getAttribute('aState') as THREE.InstancedBufferAttribute | undefined; if (!a) return;
    const S = STRIDE.panes; let changed = false;
    for (let i = 0; i < this.count; i++) {
      const o = (this.first + i) * S, state = f.panes[o] ?? 0;
      if (a.array[i * 4] === state) continue;
      a.array.set([state, f.panes[o + 1] ?? 0, f.panes[o + 2] ?? 0, f.panes[o + 4] ?? 0], i * 4); changed = true;
    }
    if (changed) a.needsUpdate = true;
  }
}
