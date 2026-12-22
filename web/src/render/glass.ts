import * as THREE from 'three';
import { glsl, target, u, type Uniforms } from './gl';
import { STRIDE, type FrameInput, type RoomSpec } from './frame';
import type { SunShadow } from './sun';
import lightChunk from './glsl/light.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import mediumChunk from './glsl/airmedium.glsl?raw';
import glassChunk from './glsl/glass.glsl?raw';
import paneVs from './glsl/pane.vert.glsl?raw';
import paneFs from './glsl/pane.frag.glsl?raw';
import paneSunFs from './glsl/panesun.frag.glsl?raw';

const phaseOnly = mediumChunk.slice(mediumChunk.indexOf('// Dust throws'), mediumChunk.indexOf('/** Light a speck'));

/** Window and partition panes: what they do to the sun, and what they look like. */
export class Glass {
  readonly mesh: THREE.Mesh;
  private readonly sunMesh: THREE.Mesh;
  private readonly sunScene = new THREE.Scene();
  readonly map = target(1024, 1024, [{ filter: THREE.LinearFilter }]);
  private readonly geometry = new THREE.InstancedBufferGeometry();
  private panes: RoomSpec['panes'] = [];
  private order: number[] = [];
  readonly own: Uniforms = { uWestCut: u(10), uSkyE: u(new THREE.Vector3()) };

  constructor(light: Uniforms, tex: Uniforms, flash: Uniforms, probes: Uniforms, private readonly sun: SunShadow) {
    const box = new THREE.BoxGeometry(1, 1, 1);
    this.geometry.index = box.index;
    this.geometry.setAttribute('position', box.getAttribute('position'));
    this.geometry.setAttribute('normal', box.getAttribute('normal'));
    const common = { glslVersion: THREE.GLSL3, depthTest: false, depthWrite: false } as const;
    this.mesh = new THREE.Mesh(this.geometry, new THREE.RawShaderMaterial({
      name: 'pane', ...common, uniforms: { ...light, ...tex, ...flash, ...probes, ...this.own }, side: THREE.FrontSide,
      blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
      vertexShader: glsl(paneVs), fragmentShader: glsl(lightChunk, phaseOnly, probesChunk, glassChunk, paneFs),
    }));
    this.sunMesh = new THREE.Mesh(this.geometry, new THREE.RawShaderMaterial({
      name: 'pane-sun', ...common, defines: { SUN_MAP: '' }, uniforms: { ...light, ...sun.casterUniforms, uSunGlass: u(null) }, side: THREE.FrontSide,
      blending: THREE.CustomBlending, blendSrc: THREE.ZeroFactor, blendDst: THREE.SrcColorFactor,
      vertexShader: glsl(paneVs), fragmentShader: glsl(glassChunk, paneSunFs),
    }));
    this.mesh.frustumCulled = this.sunMesh.frustumCulled = false;
    this.sunScene.matrixWorldAutoUpdate = false;
    this.sunScene.add(this.sunMesh);
  }

  setRoom(room: RoomSpec): void {
    this.panes = room.panes;
    const n = room.panes.length;
    const at = (size: number) => new THREE.InstancedBufferAttribute(new Float32Array(n * size), size);
    this.geometry.setAttribute('aPos', at(3)); this.geometry.setAttribute('aQuat', at(4)); this.geometry.setAttribute('aSize', at(3));
    this.geometry.setAttribute('aState', at(4)); this.geometry.setAttribute('aInfo', at(4));
    this.geometry.instanceCount = n;
    this.order = room.panes.map((_, i) => i);
  }

  update(f: FrameInput, cam: THREE.Vector3): void {
    const far = (i: number) => new THREE.Vector3(...this.panes[i]!.pos).distanceToSquared(cam);
    this.order.sort((a, b) => far(b) - far(a));
    const set = (name: string, i: number, v: ArrayLike<number>) => { const a = this.geometry.getAttribute(name) as THREE.InstancedBufferAttribute; a.array.set(v, i * a.itemSize); a.needsUpdate = true; };
    this.order.forEach((k, i) => {
      const p = this.panes[k]!, o = k * STRIDE.panes, s = f.panes;
      set('aPos', i, p.pos); set('aQuat', i, p.quat); set('aSize', i, p.size);
      set('aState', i, [s[o] ?? 0, s[o + 1] ?? 0, s[o + 2] ?? 0, s[o + 3] || (Math.sin(k * 12.9898) * 43758.5453) % 1]);
      set('aInfo', i, [s[o + 4] ?? 0, p.pos[0] < -5.5 ? 1 : 0, p.mat.includes('tempered') ? 1 : 0, p.cut === 'west' ? 1 : 0]);
    });
  }

  renderSun(r: THREE.WebGLRenderer): void {
    r.setClearColor(0xffffff, 1);
    r.setRenderTarget(this.map);
    r.clear(true, false, false);
    r.render(this.sunScene, this.sun.camera);
    r.setClearColor(0x000000, 0);
  }
}
