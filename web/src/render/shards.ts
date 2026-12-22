import * as THREE from 'three';
import { glsl, type Uniforms } from './gl';
import { STRIDE, type DamageMesh, type FrameInput } from './frame';
import { blockoutLook } from './blockout';
import { Kind, type Batch, type SurfaceFactory } from './surfaces';
import { layers, Weld } from './weld';
import holdChunk from './glsl/hold.glsl?raw';
import lightChunk from './glsl/light.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import surfaceVs from './glsl/surface.vert.glsl?raw';
import glassFs from './glsl/shardglass.frag.glsl?raw';

/** Broken pieces. Every shard has its own shape, so all of one material are welded together. */
export class Shards {
  private readonly welds = new Map<number, Weld>();
  private readonly glassMaterial: THREE.RawShaderMaterial;
  private readonly glassMeshes: THREE.Mesh[] = [];
  private seen: Float32Array = new Float32Array(0);

  constructor(private readonly factory: SurfaceFactory, light: Uniforms, tex: Uniforms, probes: Uniforms) {
    this.glassMaterial = new THREE.RawShaderMaterial({
      name: 'glass-shard', glslVersion: THREE.GLSL3, defines: { INSTANCED: '', SLOTTED: '', LAYERED: '' }, side: THREE.FrontSide, depthTest: false, depthWrite: false,
      uniforms: { ...light, ...tex, ...probes, uBase: { value: 0 }, uKind: { value: Kind.Shard }, uIndex: { value: 0 } },
      blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
      vertexShader: glsl(surfaceVs), fragmentShader: glsl(lightChunk, probesChunk, holdChunk, glassFs),
    });
  }

  /** The key every shard shares in the pose table. */
  static readonly KEY = 'shards';
  batches(): Batch[] { return [...this.welds.values()].flatMap((w) => w.batches); }
  glass(): THREE.Mesh[] { return this.glassMeshes; }
  setBase(base: number): void {
    for (const b of this.batches()) b.base.value = base;
    this.glassMaterial.uniforms.uBase!.value = base;
  }

  /** Before pieces of another world come, whose numbers stand for other shapes. */
  forget(): void { this.seen = new Float32Array(0); for (const w of this.welds.values()) w.sync([]); }

  /** Returns true when the set of draws changed. */
  update(f: FrameInput): boolean {
    const S = STRIDE.shards, n = f.shards.length / S, defs = new Float32Array(n);
    let same = n === this.seen.length;
    for (let i = 0; i < n; i++) { defs[i] = f.shards[i * S]!; same &&= defs[i] === this.seen[i]; }
    if (same) return false;
    this.seen = defs;
    const by = new Map<number, number[]>([...this.welds.keys()].map((m) => [m, []]));
    defs.forEach((d, i) => { const def = f.world.shardDefs[d], m = def && 'index' in def ? def.material : undefined; if (m !== undefined) { const l = by.get(m); if (l) l.push(i); else by.set(m, [i]); } });
    let changed = false;
    for (const [m, list] of by) {
      let w = this.welds.get(m);
      if (!w) { this.welds.set(m, (w = new Weld((g) => this.batch(g, m, f.world.materials[m]?.id ?? '')))); changed = true; }
      const items = list.map((i) => {
        const def = defs[i]!, s = f.world.shardDefs[def] as DamageMesh;
        return { key: i * 65536 + def, patch: () => ({ slot: i, positions: s.positions, normals: s.normals, layer: layers(s.positions.length / 3, s.layer, s.amount), index: s.index }) };
      });
      if (w.sync(items)) changed = true;
    }
    for (const g of this.glassMeshes) g.visible = g.geometry.drawRange.count > 0;
    return changed;
  }

  private batch(g: THREE.BufferGeometry, material: number, name: string): Batch {
    const batch = this.factory.batch(g, { mat: material, ...blockoutLook(name), procedural: false }, { kind: 'slotted', object: Kind.Shard });
    if (name.startsWith('glass')) {
      // Glass is drawn over the lit picture, never into the G-buffer or a shadow map.
      batch.hidden = true;
      const mesh = new THREE.Mesh(g, this.glassMaterial);
      mesh.frustumCulled = false; mesh.matrixAutoUpdate = false;
      this.glassMeshes.push(mesh);
    }
    return batch;
  }
}
