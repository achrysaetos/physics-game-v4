import * as THREE from 'three';
import { DataTex, glsl, u, type Uniforms } from './gl';
import { FarFirst, send } from './far';
import { STRIDE, type FrameInput, type Raft } from './frame';
import holdChunk from './glsl/hold.glsl?raw';
import lightChunk from './glsl/light.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import culletChunk from './glsl/cullet.glsl?raw';
import diceChunk from './glsl/dice.glsl?raw';
import raftVs from './glsl/raft.vert.glsl?raw';
import raftFs from './glsl/raft.frag.glsl?raw';

const PARTS = [['aPos', 3], ['aQuat', 4], ['aBox', 4], ['aDice', 4], ['aShape', 4]] as const;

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
  private readonly looks = new Map<Raft, Float32Array>();
  private readonly far = new FarFirst();
  private picks = new Uint32Array(0);
  private parts: THREE.InstancedBufferAttribute[] = [];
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
    const S = STRIDE.shards, P = f.shards, all = P.length / S, defs = f.world.shardDefs;
    if (this.picks.length < all) this.picks = new Uint32Array(all * 2);
    let n = 0;
    for (let i = 0; i < all; i++) { const d = defs[P[i * S]!]; if (d && 'raft' in d) this.picks[n++] = i; }
    this.geometry.instanceCount = n;
    this.mesh.visible = this.shade.visible = n > 0;
    if (!n) return;
    if (n > this.room) {
      this.room = Math.max(256, n * 2);
      // Otherwise three goes on drawing no more than the first size held.
      this.geometry.dispose();
      this.parts = PARTS.map(([name, size]) => {
        const a = new THREE.InstancedBufferAttribute(new Float32Array(this.room * size), size).setUsage(THREE.DynamicDrawUsage);
        this.geometry.setAttribute(name, a);
        return a;
      });
    }
    this.far.sort(this.picks, n, P, S, 1, cam);
    const { order } = this.far, [pos, quat, ...fixed] = this.parts as [THREE.InstancedBufferAttribute, THREE.InstancedBufferAttribute, ...THREE.InstancedBufferAttribute[]];
    let moved = false, changed = false;
    for (let i = 0; i < n; i++) {
      const o = order[i]! * S, look = this.look((defs[P[o]!] as { raft: Raft }).raft);
      for (let k = 0; k < 3; k++) if (pos.array[i * 3 + k] !== P[o + 1 + k]) { pos.array[i * 3 + k] = P[o + 1 + k]!; moved = true; }
      for (let k = 0; k < 4; k++) if (quat.array[i * 4 + k] !== P[o + 4 + k]) { quat.array[i * 4 + k] = P[o + 4 + k]!; moved = true; }
      for (let k = 0; k < 12; k++) { const a = fixed[k >> 2]!.array, d = i * 4 + (k & 3); if (a[d] !== look[k]) { a[d] = look[k]!; changed = true; } }
    }
    if (moved) { send(pos, n * 3); send(quat, n * 4); }
    if (changed) for (const a of fixed) send(a, n * 4);
  }

  /** What never changes about a clump: `aBox`, `aDice` and `aShape` in a row. */
  private look(r: Raft): Float32Array {
    let l = this.looks.get(r);
    if (l) return l;
    let x = 0, y = 0;
    for (let k = 0; k < r.outline.length; k += 2) { x = Math.max(x, Math.abs(r.outline[k]! - r.centreU)); y = Math.max(y, Math.abs(r.outline[k + 1]! - r.centreV)); }
    l = Float32Array.of(r.centreU, r.centreV, x + r.pitch * 0.8, y + r.pitch * 0.8, r.strikeU, r.strikeV, r.pitch, r.seed & 0xffff, r.thick / 2, this.outline(r), r.outline.length / 2, 0);
    this.looks.set(r, l);
    return l;
  }

  private outline(r: Raft): number {
    const at = this.cursor, texels = Math.ceil(r.outline.length / 4);
    if (this.outlines.ensure(at + texels)) this.tex.value = this.outlines.texture;
    this.outlines.data.set(r.outline, at * 4); this.outlines.upload();
    this.cursor += texels;
    return at;
  }
}
