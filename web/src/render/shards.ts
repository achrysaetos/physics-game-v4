import * as THREE from 'three';
import { glsl, type Uniforms } from './gl';
import { STRIDE, type DamageMesh, type FrameInput, type Origin } from './frame';
import { blockoutLook } from './blockout';
import { Skin } from './skin';
import { Kind, type Batch, type Surface, type SurfaceFactory } from './surfaces';
import { layers, Weld } from './weld';
import holdChunk from './glsl/hold.glsl?raw';
import lightChunk from './glsl/light.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import glassChunk from './glsl/glass.glsl?raw';
import { dustPhase } from './glass';
import surfaceVs from './glsl/surface.vert.glsl?raw';
import glassFs from './glsl/shardglass.frag.glsl?raw';

const isGlass = (f: FrameInput, material: number) => !!f.world.materials[material]?.id.startsWith('glass');
type Hosts = (body: number) => readonly Batch[];
/** How far round a hit pieces come from, m. */
const REACH = 0.16;

/** Broken pieces. Every shard has its own shape, so all of one look are welded together. */
export class Shards {
  /** By material, or by the surface whose face the pieces still wear. */
  private readonly welds = new Map<number | Surface, Weld>();
  private readonly skins = new Map<string, Skin | null>();
  private readonly glassMaterial: THREE.RawShaderMaterial;
  private readonly glassMeshes: THREE.Mesh[] = [];
  private seen: Float32Array = new Float32Array(0);

  constructor(private readonly factory: SurfaceFactory, light: Uniforms, tex: Uniforms, probes: Uniforms, flash: Uniforms, film: Uniforms) {
    this.glassMaterial = new THREE.RawShaderMaterial({
      name: 'glass-shard', glslVersion: THREE.GLSL3, defines: { INSTANCED: '', SLOTTED: '', LAYERED: '', HAS_UV: '', PANE_LIGHT: '' }, side: THREE.FrontSide, depthTest: false, depthWrite: false,
      uniforms: { ...light, ...tex, ...flash, ...probes, ...film, uBase: { value: 0 }, uKind: { value: Kind.Shard }, uIndex: { value: 0 } },
      blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
      vertexShader: glsl(surfaceVs), fragmentShader: glsl(lightChunk, dustPhase, probesChunk, holdChunk, glassChunk, glassFs),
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
  forget(): void { this.seen = new Float32Array(0); this.skins.clear(); for (const [k, w] of this.welds) if (typeof k === 'number') w.sync([]); else this.welds.delete(k); }

  /** Returns true when the set of draws changed. */
  update(f: FrameInput, hosts: Hosts): boolean {
    const S = STRIDE.shards, n = f.shards.length / S, defs = new Float32Array(n);
    let same = n === this.seen.length;
    for (let i = 0; i < n; i++) { defs[i] = f.shards[i * S]!; same &&= defs[i] === this.seen[i]; }
    if (same) return false;
    this.seen = defs;
    const by = new Map<number | Surface, number[]>([...this.welds.keys()].map((m) => [m, []]));
    defs.forEach((d, i) => { const def = f.world.shardDefs[d]; if (def && 'index' in def) { const m = isGlass(f, def.material) ? def.material : (this.skin(def, hosts)?.batch.surface ?? def.material), l = by.get(m); if (l) l.push(i); else by.set(m, [i]); } });
    let changed = false;
    for (const [m, list] of by) {
      let w = this.welds.get(m);
      if (!w) { this.welds.set(m, (w = typeof m === 'number' ? new Weld((g) => this.batch(g, m, f.world.materials[m]?.id ?? ''), isGlass(f, m) ? ['uv', 'home'] : []) : new Weld((g) => this.faced(g, m), ['uv', 'color']))); changed = true; }
      const glass = typeof m === 'number' && isGlass(f, m);
      const items = list.map((i) => {
        const def = defs[i]!, s = f.world.shardDefs[def] as DamageMesh;
        return { key: i * 65536 + def, patch: () => ({ slot: i, positions: s.positions, normals: s.normals, layer: layers(s.positions.length / 3, s.layer, s.amount), index: s.index, ...(glass ? inPane(s) : this.worn(s, hosts)) }) };
      });
      if (w.sync(items)) changed = true;
    }
    for (const g of this.glassMeshes) g.visible = g.geometry.drawRange.count > 0;
    return changed;
  }

  /** What is drawn where a piece broke off. All pieces of one hit share it. */
  private skin(d: DamageMesh & { from?: Origin }, hosts: Hosts): Skin | null {
    if (!d.from) return null;
    const { body, face } = d.from, key = `${body}:${face.join()}`;
    let s = this.skins.get(key);
    if (s === undefined) this.skins.set(key, (s = Skin.find(hosts(body), face, REACH, (d as { material?: number }).material ?? -1)));
    return s;
  }

  /** The texture the piece brings along. */
  private worn(d: DamageMesh & { from?: Origin }, hosts: Hosts): { uv: Float32Array; color: Float32Array } | undefined {
    const skin = this.skin(d, hosts);
    if (!skin) return undefined;
    const n = d.positions.length / 3, L = d.from!.lay, uv = new Float32Array(n * 2), color = new Float32Array(n * 4);
    for (let i = 0; i < n; i++) {
      const x = d.positions[i * 3]!, y = d.positions[i * 3 + 1]!, z = d.positions[i * 3 + 2]!;
      const spot = skin.at(L[0]! + L[3]! * x + L[6]! * y + L[9]! * z, L[1]! + L[4]! * x + L[7]! * y + L[10]! * z);
      uv.set(spot.uv, i * 2); color.set(spot.tint, i * 4);
    }
    return { uv, color };
  }

  private faced(g: THREE.BufferGeometry, surface: Surface): Batch {
    const { cut: _, morph: _m, lightMap: _l, ...look } = surface;
    return this.factory.batch(g, { ...look, dust: 0 }, { kind: 'slotted', object: Kind.Shard });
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

/** Where every vertex of a shard was in its pane: in the room, and counted from the hole (u, v). */
function inPane(d: DamageMesh & { from?: Origin }): { uv: Float32Array; home: Float32Array } | undefined {
  if (!d.from) return undefined;
  const n = d.positions.length / 3, { face: F, lay: L } = d.from, uv = new Float32Array(n * 2), home = new Float32Array(n * 3);
  const put = (f: ArrayLike<number>, p: readonly number[], k: number) => f[k]! + f[3 + k]! * p[0]! + f[6 + k]! * p[1]! + f[9 + k]! * p[2]!;
  for (let i = 0; i < n; i++) {
    const p = [d.positions[i * 3]!, d.positions[i * 3 + 1]!, d.positions[i * 3 + 2]!], q = [put(L, p, 0), put(L, p, 1), put(L, p, 2)];
    uv.set([q[0]!, q[1]!], i * 2); home.set([put(F, q, 0), put(F, q, 1), put(F, q, 2)], i * 3);
  }
  return { uv, home };
}
