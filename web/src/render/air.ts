import * as THREE from 'three';
import { Pass, glsl, u, type Uniforms } from './gl';
import { AIR_FULL, GRAIN, STRIDE, type AirGrid, type FrameInput, type RoomSpec } from './frame';
import lightChunk from './glsl/light.glsl?raw';
import mediumChunk from './glsl/airmedium.glsl?raw';
import airFs from './glsl/air.frag.glsl?raw';
import motesVs from './glsl/motes.vert.glsl?raw';
import motesFs from './glsl/motes.frag.glsl?raw';
import grainsVs from './glsl/grains.vert.glsl?raw';
import grainsFs from './glsl/grains.frag.glsl?raw';

const MOTES = 26000;
/** Extinction per metre of the dust that never settles: people have been cutting and sanding here. */
const HAZE = 0.0105;
const quad = (): THREE.InstancedBufferGeometry => {
  const g = new THREE.InstancedBufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3));
  g.setIndex([0, 1, 2, 0, 2, 3]);
  return g;
};

/** Everything that hangs in the room: haze, single motes, and puffs of dust and smoke. */
export class Air {
  readonly pass: Pass;
  readonly motes: THREE.Mesh;
  readonly grains: THREE.Mesh;
  private readonly grid = u<THREE.Data3DTexture>(emptyGrid());
  private readonly box: Uniforms;
  readonly lens: Uniforms = { uLens: u(0), uFocus: u(1) };
  private pos = new Float32Array(0);
  private look = new Float32Array(0);

  constructor(light: Uniforms, tex: Uniforms, flash: Uniforms, outSize: THREE.IUniform<THREE.Vector2>) {
    this.box = { uAirMin: u(new THREE.Vector3()), uAirSize: u(new THREE.Vector3(1, 1, 1)), uAirGrid: this.grid, uAirFull: u(AIR_FULL), uHaze: u(HAZE) };
    const all = { ...light, ...tex, ...flash, ...this.box, ...this.lens, uOutSize: outSize };
    this.pass = new Pass('air', glsl(lightChunk, mediumChunk, airFs), all);
    const add = { glslVersion: THREE.GLSL3, uniforms: all, depthTest: false, depthWrite: false, side: THREE.DoubleSide, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor } as const;
    const mg = quad(); mg.instanceCount = MOTES;
    this.motes = new THREE.Mesh(mg, new THREE.RawShaderMaterial({ name: 'motes', ...add, blendDst: THREE.OneFactor, vertexShader: glsl(lightChunk, mediumChunk, motesVs), fragmentShader: glsl(motesFs) }));
    this.grains = new THREE.Mesh(quad(), new THREE.RawShaderMaterial({ name: 'grains', ...add, blendDst: THREE.OneMinusSrcAlphaFactor, vertexShader: glsl(lightChunk, mediumChunk, grainsVs), fragmentShader: glsl(lightChunk, mediumChunk, grainsFs) }));
    this.motes.frustumCulled = this.grains.frustumCulled = false;
  }

  setRoom(room: RoomSpec): void {
    (this.box.uAirMin!.value as THREE.Vector3).set(-room.size[0] / 2, 0, -room.size[2] / 2);
    (this.box.uAirSize!.value as THREE.Vector3).set(room.size[0], room.size[1], room.size[2]);
  }

  update(f: FrameInput, cam: THREE.Vector3, haze: number): void {
    this.setGrid(f.air);
    this.box.uHaze!.value = HAZE * haze;
    const extra = threads(f);
    const S = STRIDE.grains, n = f.grains.length / S, m = extra.length / S, total = n + m;
    const g = this.grains.geometry as THREE.InstancedBufferGeometry;
    if (this.pos.length < total * 4) {
      const size = Math.max(256, total * 2) * 4;
      this.pos = new Float32Array(size); this.look = new Float32Array(size);
      g.setAttribute('aPos', new THREE.InstancedBufferAttribute(this.pos, 4).setUsage(THREE.DynamicDrawUsage));
      g.setAttribute('aLook', new THREE.InstancedBufferAttribute(this.look, 4).setUsage(THREE.DynamicDrawUsage));
    }
    g.instanceCount = total;
    this.grains.visible = total > 0;
    if (!total) return;
    const at = (i: number, k: number) => (i < n ? f.grains[i * S + k]! : extra[(i - n) * S + k]!);
    const far = new Float32Array(total), order = new Uint32Array(total);
    for (let i = 0; i < total; i++) { order[i] = i; far[i] = (at(i, 0) - cam.x) ** 2 + (at(i, 1) - cam.y) ** 2 + (at(i, 2) - cam.z) ** 2; }
    order.sort((a, b) => far[b]! - far[a]!);
    for (let j = 0; j < total; j++) {
      const i = order[j]!, o = j * 4;
      for (let k = 0; k < 4; k++) { this.pos[o + k] = at(i, k); this.look[o + k] = at(i, 4 + k); }
    }
    g.getAttribute('aPos').needsUpdate = true;
    g.getAttribute('aLook').needsUpdate = true;
  }

  private setGrid(a: AirGrid | null): void {
    const t = this.grid.value;
    if (!a) { if (t.image.width !== 1) { t.dispose(); this.grid.value = emptyGrid(); } return; }
    if (t.image.width === a.nx && t.image.height === a.ny && t.image.depth === a.nz) { (t.image.data as Uint8Array).set(a.density); t.needsUpdate = true; return; }
    t.dispose();
    this.grid.value = grid(a.density.slice(), a.nx, a.ny, a.nz);
  }
}
function grid(data: Uint8Array, x: number, y: number, z: number): THREE.Data3DTexture {
  const t = new THREE.Data3DTexture(data as Uint8Array<ArrayBuffer>, x, y, z);
  t.format = THREE.RedFormat; t.type = THREE.UnsignedByteType; t.minFilter = t.magFilter = THREE.LinearFilter; t.unpackAlignment = 1; t.needsUpdate = true;
  return t;
}
const emptyGrid = () => grid(new Uint8Array(1), 1, 1, 1);

const BEADS = 56;
/** Beads of smoke along the thread that rises from each case still hot. A pure function of the frame. */
function threads(f: FrameInput): number[] {
  const S = STRIDE.rounds, R = f.rounds, out: number[] = [], t = f.time;
  for (let o = 0; o < R.length; o += S) {
    const heat = R[o + 8]!;
    if (heat < 0.12 || R[o]! % 2 === 0) continue;
    // The open mouth is the case's +Z end.
    const x = R[o + 4]!, y = R[o + 5]!, z = R[o + 6]!, w = R[o + 7]!, m = 0.009, seed = (o * 0.6180339) % 1;
    const px = R[o + 1]! + 2 * (x * z + w * y) * m, py = R[o + 2]! + 2 * (y * z - w * x) * m, pz = R[o + 3]! + (1 - 2 * (x * x + y * y)) * m;
    // Beads widen as they climb, and their spacing widens with them, so they always overlap.
    const rise = 0.10 + 0.16 * heat, grow = Math.log(1 + (rise * 0.035) / 0.0018) / BEADS;
    for (let i = 0; i < BEADS; i++) {
      const s = (0.0018 / 0.035) * (Math.exp(grow * i) - 1), k = s * 26, wave = s * s * 14;
      out.push(px + wave * 0.05 * Math.sin(k - t * 7 + seed * 20) + 0.02 * s, py + s, pz + wave * 0.05 * Math.sin(k * 0.8 - t * 5.4 + seed * 31),
        0.0018 + s * 0.035, 0.06 * heat * (1 - s / rise) ** 1.5, GRAIN.smoke, 0, seed);
    }
  }
  return out;
}
