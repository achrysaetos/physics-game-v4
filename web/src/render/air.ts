import * as THREE from 'three';
import { Pass, glsl, u, type Uniforms } from './gl';
import { FarFirst, send } from './far';
import { GRAIN, STRIDE, type AirGrid, type FrameInput, type RoomSpec } from './frame';
import holdChunk from './glsl/hold.glsl?raw';
import lightChunk from './glsl/light.glsl?raw';
import mediumChunk from './glsl/airmedium.glsl?raw';
import airFs from './glsl/air.frag.glsl?raw';
import motesVs from './glsl/motes.vert.glsl?raw';
import motesFs from './glsl/motes.frag.glsl?raw';
import grainChunk from './glsl/grain.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import culletChunk from './glsl/cullet.glsl?raw';
import chipsVs from './glsl/chips.vert.glsl?raw';
import chipsFs from './glsl/chips.frag.glsl?raw';

const MOTES = 26000;
/** Extinction per metre of the dust that never settles: people have been cutting and sanding here. Three times as much is a brown veil before
 * everything in the shade as soon as the camera looks through a sunbeam. */
const HAZE = 0.0036;
const quad = (): THREE.InstancedBufferGeometry => {
  const g = new THREE.InstancedBufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3));
  g.setIndex([0, 1, 2, 0, 2, 3]);
  return g;
};

/** A row of `grains` drawn one quad each, farthest first. */
class Sprites {
  readonly mesh: THREE.Mesh;
  private pos = new Float32Array(0);
  private look = new Float32Array(0);
  private readonly far = new FarFirst();

  constructor(material: THREE.Material) { this.mesh = new THREE.Mesh(quad(), material); this.mesh.frustumCulled = false; }

  /** `picks` holds the rows to draw in its first `n` places. */
  update(rows: Float32Array, picks: Uint32Array, n: number, cam: THREE.Vector3): void {
    const S = STRIDE.grains, g = this.mesh.geometry as THREE.InstancedBufferGeometry;
    if (this.pos.length < n * 4) {
      const size = Math.max(256, n * 2) * 4;
      this.pos = new Float32Array(size); this.look = new Float32Array(size);
      // Otherwise three goes on drawing no more than the first size held.
      g.dispose();
      g.setAttribute('aPos', new THREE.InstancedBufferAttribute(this.pos, 4).setUsage(THREE.DynamicDrawUsage));
      g.setAttribute('aLook', new THREE.InstancedBufferAttribute(this.look, 4).setUsage(THREE.DynamicDrawUsage));
    }
    g.instanceCount = n;
    this.mesh.visible = n > 0;
    if (!n) return;
    this.far.sort(picks, n, rows, S, 0, cam);
    const { pos, look } = this, { order } = this.far;
    let moved = false, changed = false;
    for (let j = 0; j < n; j++) for (let k = 0, o = order[j]! * S, d = j * 4; k < 4; k++) {
      const a = rows[o + k]!, b = rows[o + 4 + k]!;
      if (pos[d + k] !== a) { pos[d + k] = a; moved = true; }
      if (look[d + k] !== b) { look[d + k] = b; changed = true; }
    }
    if (moved) send(g.getAttribute('aPos') as THREE.BufferAttribute, n * 4);
    if (changed) send(g.getAttribute('aLook') as THREE.BufferAttribute, n * 4);
  }
}
const CHIPS: ReadonlySet<number> = new Set([GRAIN.crumb, GRAIN.splinter, GRAIN.fibre]);

/** What hangs in the whole room, haze and single motes, and the smallest solid pieces. */
export class Air {
  readonly pass: Pass;
  readonly motes: THREE.Mesh;
  private readonly chips: Sprites;
  private picks = new Uint32Array(0);
  private readonly grid = u<THREE.Data3DTexture>(emptyGrid());
  /** What the shaders need to know about the haze. */
  readonly box: Uniforms;
  readonly lens: Uniforms = { uLens: u(0), uFocus: u(1) };

  constructor(light: Uniforms, tex: Uniforms, flash: Uniforms, probes: Uniforms, outSize: THREE.IUniform<THREE.Vector2>) {
    this.box = { uAirMin: u(new THREE.Vector3()), uAirSize: u(new THREE.Vector3(1, 1, 1)), uAirGrid: this.grid, uHaze: u(HAZE), uDrift: u(drift()) };
    const all = { ...light, ...tex, ...flash, ...this.box, ...this.lens, uOutSize: outSize };
    this.pass = new Pass('air', glsl(lightChunk, mediumChunk, airFs), all);
    const add = { glslVersion: THREE.GLSL3, uniforms: all, depthTest: false, depthWrite: false, side: THREE.DoubleSide, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor } as const;
    const mg = quad(); mg.instanceCount = MOTES;
    this.motes = new THREE.Mesh(mg, new THREE.RawShaderMaterial({ name: 'motes', ...add, blendDst: THREE.OneFactor, vertexShader: glsl(lightChunk, mediumChunk, motesVs), fragmentShader: glsl(holdChunk, motesFs) }));
    const over = { ...add, blendDst: THREE.OneMinusSrcAlphaFactor } as const;
    this.chips = new Sprites(new THREE.RawShaderMaterial({ name: 'chips', ...over, uniforms: { ...all, ...probes }, vertexShader: glsl(lightChunk, chipsVs), fragmentShader: glsl(lightChunk, probesChunk, holdChunk, culletChunk, grainChunk, chipsFs) }));
    this.motes.frustumCulled = false;
  }

  setRoom(room: RoomSpec): void {
    (this.box.uAirMin!.value as THREE.Vector3).set(-room.size[0] / 2, 0, -room.size[2] / 2);
    (this.box.uAirSize!.value as THREE.Vector3).set(room.size[0], room.size[1], room.size[2]);
  }

  update(f: FrameInput, cam: THREE.Vector3, haze: number): void {
    this.setGrid(f.air);
    this.box.uHaze!.value = HAZE * haze;
    const S = STRIDE.grains, all = f.grains.length / S;
    if (this.picks.length < all) this.picks = new Uint32Array(all * 2);
    let n = 0;
    for (let i = 0; i < all; i++) {
      const kind = f.grains[i * S + 5]! & 15;
      if (CHIPS.has(kind) || (kind === GRAIN.mist && f.grains[i * S + 3]! <= 0.004)) this.picks[n++] = i;
    }
    this.chips.update(f.grains, this.picks, n, cam);
  }

  /** The solid pieces; `Veil` draws the clouds around them. */
  get grains(): THREE.Mesh { return this.chips.mesh; }

  private setGrid(a: AirGrid | null): void {
    const t = this.grid.value;
    if (!a) { if (t.image.width !== 1) { t.dispose(); this.grid.value = emptyGrid(); } return; }
    let d = t.image.data as unknown as Uint16Array;
    const fits = t.image.width === a.nx && t.image.height === a.ny && t.image.depth === a.nz;
    if (!fits) d = new Uint16Array(a.density.length);
    // A single puff changes a cell by less than a byte could tell apart.
    for (let i = 0; i < d.length; i++) d[i] = THREE.DataUtils.toHalfFloat(a.density[i]!);
    if (fits) { t.needsUpdate = true; return; }
    t.dispose();
    this.grid.value = grid(d, a.nx, a.ny, a.nz);
  }
}
function grid(data: Uint8Array | Uint16Array, x: number, y: number, z: number): THREE.Data3DTexture {
  const t = new THREE.Data3DTexture(data as Uint8Array<ArrayBuffer>, x, y, z);
  t.format = THREE.RedFormat; t.type = data instanceof Uint16Array ? THREE.HalfFloatType : THREE.UnsignedByteType; t.minFilter = t.magFilter = THREE.LinearFilter; t.unpackAlignment = 1; t.needsUpdate = true;
  return t;
}
const emptyGrid = () => grid(new Uint8Array(1), 1, 1, 1);

/** Smooth noise 16 cells wide that repeats, two texels a cell. */
function drift(): THREE.Data3DTexture {
  const N = 32, at = Float32Array.from({ length: 4096 }, () => 0), d = new Uint8Array(N ** 3);
  for (let i = 0, s = 1; i < at.length; i++) { s = Math.imul(s ^ (s >>> 15), 0x2c1b3c6d) + 0x9e3779b9 | 0; at[i] = ((s ^ (s >>> 13)) >>> 0) / 2 ** 32; }
  const cell = (x: number, y: number, z: number) => at[(x & 15) + 16 * (y & 15) + 256 * (z & 15)]!;
  for (let z = 0; z < N; z++) for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    // Half way between two cells the eased blend is a plain mean.
    let sum = 0;
    for (let k = 0; k < 8; k++) sum += cell((x + (k & 1)) >> 1, (y + ((k >> 1) & 1)) >> 1, (z + (k >> 2)) >> 1);
    d[x + N * (y + N * z)] = (sum / 8) * 255;
  }
  const t = grid(d, N, N, N);
  t.wrapS = t.wrapT = t.wrapR = THREE.RepeatWrapping;
  return t;
}
