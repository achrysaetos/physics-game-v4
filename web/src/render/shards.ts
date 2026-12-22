import * as THREE from 'three';
import { glsl, type Uniforms } from './gl';
import { STRIDE, type FrameInput, type WorldDefs } from './frame';
import { blockoutLook } from './blockout';
import { Kind, type Batch, type SurfaceFactory } from './surfaces';
import lightChunk from './glsl/light.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import surfaceVs from './glsl/surface.vert.glsl?raw';
import glassFs from './glsl/shardglass.frag.glsl?raw';

/**
 * Broken pieces. Every shard has its own shape, so all of one material are welded into one buffer whose
 * vertices know which pose they follow: a few draws however much is broken.
 */
export class Shards {
  private defs: number[] = [];
  private readonly groups = new Map<number, { batch: Batch; glass: THREE.Mesh | null }>();
  private readonly glassMaterial: THREE.RawShaderMaterial;

  constructor(private readonly factory: SurfaceFactory, light: Uniforms, tex: Uniforms, probes: Uniforms) {
    this.glassMaterial = new THREE.RawShaderMaterial({
      name: 'glass-shard', glslVersion: THREE.GLSL3, defines: { INSTANCED: '', SLOTTED: '' }, side: THREE.FrontSide, depthTest: false, depthWrite: false,
      uniforms: { ...light, ...tex, ...probes, uBase: { value: 0 }, uKind: { value: Kind.Shard }, uIndex: { value: 0 } },
      blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
      vertexShader: glsl(surfaceVs), fragmentShader: glsl(lightChunk, probesChunk, glassFs),
    });
  }

  /** The key every shard shares in the pose table. */
  static readonly KEY = 'shards';
  batches(): Batch[] { return [...this.groups.values()].map((g) => g.batch); }
  glass(): THREE.Mesh[] { return [...this.groups.values()].flatMap((g) => (g.glass ? [g.glass] : [])); }
  setBase(base: number): void {
    for (const g of this.groups.values()) g.batch.base.value = base;
    this.glassMaterial.uniforms.uBase!.value = base;
  }

  /** Returns true when the set of draws changed. */
  update(f: FrameInput): boolean {
    const S = STRIDE.shards, n = f.shards.length / S;
    let same = n === this.defs.length;
    for (let i = 0; i < n && same; i++) same = this.defs[i] === f.shards[i * S];
    if (same) return false;
    this.defs = Array.from({ length: n }, (_, i) => f.shards[i * S]!);
    this.rebuild(f.world);
    return true;
  }

  private rebuild(world: WorldDefs): void {
    const by = new Map<number, number[]>();
    this.defs.forEach((d, i) => { const m = world.shardDefs[d]?.material; if (m !== undefined) by.set(m, [...(by.get(m) ?? []), i]); });
    for (const [m, g] of this.groups) if (!by.has(m)) { g.batch.mesh.geometry.dispose(); this.groups.delete(m); }
    for (const [m, list] of by) {
      let verts = 0, tris = 0;
      for (const i of list) { const d = world.shardDefs[this.defs[i]!]!; verts += d.positions.length / 3; tris += d.index.length; }
      const pos = new Float32Array(verts * 3), nor = new Float32Array(verts * 3), slot = new Float32Array(verts), inner = new Float32Array(verts), index = new Uint32Array(tris);
      let v = 0, t = 0;
      for (const i of list) {
        const d = world.shardDefs[this.defs[i]!]!, k = d.positions.length / 3;
        pos.set(d.positions, v * 3); nor.set(d.normals ?? faceNormals(d.positions, d.index), v * 3);
        if (d.inner) inner.set(d.inner, v);
        slot.fill(i, v, v + k);
        for (let a = 0; a < d.index.length; a++) index[t + a] = d.index[a]! + v;
        v += k; t += d.index.length;
      }
      const g = new THREE.BufferGeometry();
      g.setAttribute('position', new THREE.BufferAttribute(pos, 3)); g.setAttribute('normal', new THREE.BufferAttribute(nor, 3));
      g.setAttribute('aSlot', new THREE.BufferAttribute(slot, 1)); g.setAttribute('inner', new THREE.BufferAttribute(inner, 1));
      g.setIndex(new THREE.BufferAttribute(index, 1));
      const old = this.groups.get(m), name = world.materials[m]?.id ?? '';
      if (old) { old.batch.mesh.geometry.dispose(); old.batch.mesh.geometry = g; if (old.glass) old.glass.geometry = g; continue; }
      const batch = this.factory.batch(g, { mat: m, ...blockoutLook(name) }, { kind: 'slotted', object: Kind.Shard });
      let glass: THREE.Mesh | null = null;
      if (name.startsWith('glass')) { glass = new THREE.Mesh(g, this.glassMaterial); glass.frustumCulled = false; batch.hidden = true; }
      this.groups.set(m, { batch, glass });
    }
  }
}

function faceNormals(p: Float32Array, index: ArrayLike<number>): Float32Array {
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(p, 3)); g.setIndex(Array.from(index)); g.computeVertexNormals();
  return g.getAttribute('normal').array as Float32Array;
}
