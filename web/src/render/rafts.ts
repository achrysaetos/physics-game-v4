import * as THREE from 'three';
import { DataTex, glsl, u, type Uniforms } from './gl';
import { STRIDE, type FrameInput, type Raft } from './frame';
import holdChunk from './glsl/hold.glsl?raw';
import lightChunk from './glsl/light.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import culletChunk from './glsl/cullet.glsl?raw';
import diceChunk from './glsl/dice.glsl?raw';
import raftVs from './glsl/raft.vert.glsl?raw';
import raftFs from './glsl/raft.frag.glsl?raw';

/**
 * Clumps of tempered glass: one box each, whatever the number of dice, which the shader finds by itself.
 * A shop pane is about 40,000 dice; as triangles that would be three million vertices.
 */
export class Rafts {
  readonly mesh: THREE.Mesh;
  /** The same boxes as the sun sees them. */
  readonly shade: THREE.Mesh;
  private readonly geometry = new THREE.InstancedBufferGeometry();
  private readonly outlines = new DataTex(1024, 2);
  private readonly tex = u<THREE.Texture>(this.outlines.texture);
  private readonly first = new Map<Raft, number>();
  private cursor = 0;
  private room = 0;

  constructor(light: Uniforms, tex: Uniforms, probes: Uniforms, sunCaster: Uniforms) {
    const box = new THREE.BoxGeometry(1, 1, 1);
    this.geometry.index = box.index;
    this.geometry.setAttribute('position', box.getAttribute('position'));
    this.geometry.instanceCount = 0;
    const common = { glslVersion: THREE.GLSL3, side: THREE.FrontSide, depthTest: false, depthWrite: false, blending: THREE.CustomBlending } as const;
    this.mesh = new THREE.Mesh(this.geometry, new THREE.RawShaderMaterial({
      name: 'raft', ...common, uniforms: { ...light, ...tex, ...probes, uRafts: this.tex }, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
      vertexShader: glsl(raftVs), fragmentShader: glsl(lightChunk, probesChunk, holdChunk, '#define CULLET', culletChunk, diceChunk, raftFs),
    }));
    this.shade = new THREE.Mesh(this.geometry, new THREE.RawShaderMaterial({
      name: 'raft-sun', ...common, defines: { SUN_MAP: '' }, uniforms: { ...light, ...sunCaster, uSunGlass: u(null), uRafts: this.tex }, blendSrc: THREE.ZeroFactor, blendDst: THREE.SrcColorFactor,
      vertexShader: glsl(raftVs), fragmentShader: glsl(diceChunk, raftFs),
    }));
    for (const m of [this.mesh, this.shade]) { m.frustumCulled = false; m.matrixAutoUpdate = false; m.visible = false; }
  }

  update(f: FrameInput, cam: THREE.Vector3): void {
    const S = STRIDE.shards, P = f.shards, list: { o: number; raft: Raft; far: number }[] = [];
    for (let o = 0; o < P.length; o += S) {
      const d = f.world.shardDefs[P[o]!];
      if (d && 'raft' in d) list.push({ o, raft: d.raft, far: (P[o + 1]! - cam.x) ** 2 + (P[o + 2]! - cam.y) ** 2 + (P[o + 3]! - cam.z) ** 2 });
    }
    this.geometry.instanceCount = list.length;
    this.mesh.visible = this.shade.visible = list.length > 0;
    if (!list.length) return;
    list.sort((a, b) => b.far - a.far);
    if (list.length > this.room) {
      this.room = Math.max(256, list.length * 2);
      // Otherwise three goes on drawing no more than the first size held.
      this.geometry.dispose();
      for (const [name, size] of [['aPos', 3], ['aQuat', 4], ['aBox', 4], ['aDice', 4], ['aShape', 4]] as const)
        this.geometry.setAttribute(name, new THREE.InstancedBufferAttribute(new Float32Array(this.room * size), size).setUsage(THREE.DynamicDrawUsage));
    }
    const at = (name: string) => { const a = this.geometry.getAttribute(name) as THREE.InstancedBufferAttribute; a.needsUpdate = true; return a.array; };
    const pos = at('aPos'), quat = at('aQuat'), box = at('aBox'), dice = at('aDice'), shape = at('aShape');
    list.forEach(({ o, raft: r }, i) => {
      pos.set([P[o + 1]!, P[o + 2]!, P[o + 3]!], i * 3); quat.set([P[o + 4]!, P[o + 5]!, P[o + 6]!, P[o + 7]!], i * 4);
      let x = 0, y = 0;
      for (let k = 0; k < r.outline.length; k += 2) { x = Math.max(x, Math.abs(r.outline[k]! - r.centreU)); y = Math.max(y, Math.abs(r.outline[k + 1]! - r.centreV)); }
      box.set([r.centreU, r.centreV, x + r.pitch * 0.8, y + r.pitch * 0.8], i * 4);
      dice.set([r.strikeU, r.strikeV, r.pitch, r.seed & 0xffff], i * 4);
      shape.set([r.thick / 2, this.outline(r), r.outline.length / 2, 0], i * 4);
    });
  }

  private outline(r: Raft): number {
    let at = this.first.get(r);
    if (at !== undefined) return at;
    at = this.cursor; this.first.set(r, at);
    const texels = Math.ceil(r.outline.length / 4);
    if (this.outlines.ensure(at + texels)) this.tex.value = this.outlines.texture;
    this.outlines.data.set(r.outline, at * 4); this.outlines.upload();
    this.cursor += texels;
    return at;
  }
}
