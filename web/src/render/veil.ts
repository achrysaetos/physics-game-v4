import * as THREE from 'three';
import { Pass, efficacy, glsl, kelvinRGB, target, u, type Uniforms } from './gl';
import { GRAIN, STRIDE, type FrameInput } from './frame';
import lightChunk from './glsl/light.glsl?raw';
import mediumChunk from './glsl/airmedium.glsl?raw';
import grainChunk from './glsl/grain.glsl?raw';
import splatVs from './glsl/splat.glsl?raw';
import splatFs from './glsl/splatfs.glsl?raw';
import cloudVs from './glsl/cloud.vert.glsl?raw';
import cloudFs from './glsl/cloud.frag.glsl?raw';
import glowVs from './glsl/glow.vert.glsl?raw';
import glowFs from './glsl/glow.frag.glsl?raw';
import veilFs from './glsl/veil.frag.glsl?raw';

const UP = new THREE.Vector3(0, 1, 0);

/** One quad for each blob, its numbers side by side in one buffer. */
class Blobs {
  readonly mesh: THREE.Mesh;
  data = new Float32Array(0);
  private readonly floats: number;
  constructor(material: THREE.Material, private readonly parts: readonly (readonly [string, number])[]) {
    this.floats = parts.reduce((n, p) => n + p[1], 0);
    const g = new THREE.InstancedBufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3));
    g.setIndex([0, 1, 2, 0, 2, 3]);
    this.mesh = new THREE.Mesh(g, material); this.mesh.frustumCulled = false;
  }
  /** Room for `n`; what was in it is lost. */
  need(n: number): Float32Array {
    if (this.data.length >= n * this.floats) return this.data;
    const g = this.mesh.geometry as THREE.InstancedBufferGeometry;
    this.data = new Float32Array(Math.max(512, n * 2) * this.floats);
    // Otherwise three goes on drawing no more than the first size held.
    g.dispose();
    const all = new THREE.InstancedInterleavedBuffer(this.data, this.floats).setUsage(THREE.DynamicDrawUsage);
    let at = 0;
    for (const [name, size] of this.parts) { g.setAttribute(name, new THREE.InterleavedBufferAttribute(all, size, at)); at += size; }
    return this.data;
  }
  send(n: number): void {
    const g = this.mesh.geometry as THREE.InstancedBufferGeometry;
    g.instanceCount = n; this.mesh.visible = n > 0;
    if (n) { const b = (g.getAttribute('aAt') as THREE.InterleavedBufferAttribute).data as THREE.InstancedInterleavedBuffer; b.clearUpdateRanges(); b.addUpdateRange(0, n * this.floats); b.needsUpdate = true; }
  }
}

/** How much of a crowd of clouds lies between each of them and a far light. Along every line toward the light their spread is taken as a bell curve. */
class Shade {
  private static readonly SIZE = 1 << 14;
  private static readonly CELL = 0.03;
  private readonly key = new Int32Array(Shade.SIZE);
  private readonly sums = new Float64Array(Shade.SIZE * 3);
  private readonly wide = new Float64Array(9); private readonly high = new Float64Array(9);
  private readonly a = new THREE.Vector3(); private readonly b = new THREE.Vector3(); private readonly d = new THREE.Vector3();
  private slot(i: number, j: number, add: boolean): number {
    const k = (((i & 0x7fff) << 16) | (j & 0xffff)) + 1;
    let s = (Math.imul(k, 0x9e3779b1) >>> 18) & (Shade.SIZE - 1);
    for (let n = 0; n < 24; n++, s = (s + 1) & (Shade.SIZE - 1)) { if (this.key[s] === k) return s; if (this.key[s] === 0) { if (!add) return -1; this.key[s] = k; return s; } }
    return -1;
  }
  /** `rows` as `FrameInput.clouds`. */
  fill(rows: Float32Array, toward: THREE.Vector3): void {
    const S = STRIDE.clouds, C = Shade.CELL, { a, b, d, sums, wide, high } = this;
    this.key.fill(0); sums.fill(0);
    d.copy(toward); a.crossVectors(d, Math.abs(d.y) > 0.9 ? new THREE.Vector3(1, 0, 0) : UP).normalize(); b.crossVectors(a, d);
    for (let o = 0; o < rows.length; o += S) {
      const x = rows[o]!, y = rows[o + 1]!, z = rows[o + 2]!, area = rows[o + 9]!, var_ = Math.max((rows[o + 3]! + rows[o + 4]! + rows[o + 5]!) / 3, 1e-8);
      const s = (x * a.x + y * a.y + z * a.z) / C, t = (x * b.x + y * b.y + z * b.z) / C, w = x * d.x + y * d.y + z * d.z;
      const r = Math.min(Math.ceil(1.6 * Math.sqrt(var_) / C + 0.5), 4), i0 = Math.round(s), j0 = Math.round(t), q = 0.5 / (var_ / (C * C) + 0.12);
      let across = 0, along = 0;
      for (let i = -r; i <= r; i++) { across += wide[i + r] = Math.exp(-q * (i0 + i - s) ** 2); along += high[i + r] = Math.exp(-q * (j0 + i - t) ** 2); }
      const each = area / (across * along * C * C), w2 = w * w + var_;
      for (let i = -r; i <= r; i++) for (let j = -r; j <= r; j++) {
        const m = each * wide[i + r]! * high[j + r]!, k = this.slot(i0 + i, j0 + j, true) * 3;
        if (k < 0) continue;
        sums[k]! += m; sums[k + 1]! += m * w; sums[k + 2]! += m * w2;
      }
    }
  }
  /** Optical depth from a point toward the light, and along the whole line through it. */
  at(x: number, y: number, z: number, out: [number, number]): void {
    const { a, b, d, sums } = this, C = Shade.CELL, s = (x * a.x + y * a.y + z * a.z) / C, t = (x * b.x + y * b.y + z * b.z) / C, w = x * d.x + y * d.y + z * d.z;
    const i0 = Math.floor(s), j0 = Math.floor(t);
    out[0] = out[1] = 0;
    for (let i = 0; i < 2; i++) for (let j = 0; j < 2; j++) {
      const k = this.slot(i0 + i, j0 + j, false) * 3;
      if (k < 0) continue;
      const m = sums[k]!, mean = sums[k + 1]! / m, wide = Math.sqrt(Math.max(sums[k + 2]! / m - mean * mean, 1e-8)), share = (i ? s - i0 : 1 - s + i0) * (j ? t - j0 : 1 - t + j0) * m;
      out[0] += share / (1 + Math.exp((-1.7 * (mean - w)) / wide)); out[1] += share;
    }
  }
}

/** Smoke, dust and flame. The simulation hands over small Gaussian clouds, so their picture, blur and depth are worked out exactly and nothing here is made up. */
export class Veil {
  private readonly clouds: Blobs;
  private readonly glow: Blobs;
  private readonly scene = new THREE.Scene();
  private readonly laid: Pass;
  private half: THREE.WebGLRenderTarget | null = null;
  private readonly size = u(new THREE.Vector2());
  private readonly onlyFine = u(0);
  private readonly open = u(0.5);
  /** What hangs in the air as last drawn, at half size, and whether anything did. For whoever has to tell it from the room behind. */
  readonly drawn = { uVeil: u<THREE.Texture | null>(null), uVeiled: u(0) };
  private readonly sun = new Shade();
  private readonly sky = new Shade();
  private rows = new Float32Array(0);
  private readonly tones = new Map<number, THREE.Color>();

  /** `all` holds what the air and the flash light know. */
  constructor(all: Uniforms, tex: Uniforms, private readonly out: THREE.IUniform<THREE.Vector2>, private readonly toSun: THREE.Vector3) {
    const uniforms = { ...all, ...tex, uOutSize: out, uSize: this.size, uOpen: this.open, uFine: this.onlyFine };
    const params = { glslVersion: THREE.GLSL3, uniforms, depthTest: false, depthWrite: false, side: THREE.DoubleSide, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor } as const;
    this.clouds = new Blobs(new THREE.RawShaderMaterial({ name: 'clouds', ...params, vertexShader: glsl(lightChunk, mediumChunk, grainChunk, splatVs, cloudVs), fragmentShader: glsl(splatFs, cloudFs) }), [['aAt', 4], ['aVar', 3], ['aCov', 3], ['aLook', 4]]);
    this.glow = new Blobs(new THREE.RawShaderMaterial({ name: 'glow', ...params, vertexShader: glsl(splatVs, glowVs), fragmentShader: glsl(splatFs, glowFs) }), [['aAt', 4], ['aVar', 3], ['aCov', 3], ['aHot', 3]]);
    this.scene.matrixWorldAutoUpdate = false;
    this.laid = new Pass('veil', glsl(veilFs), { ...uniforms, ...this.drawn }, { blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor, blendSrcAlpha: THREE.ZeroFactor, blendDstAlpha: THREE.OneFactor });
  }

  resize(w: number, h: number): void { this.half?.dispose(); this.half = target(Math.ceil(w / 2), Math.ceil(h / 2), [{}]); this.drawn.uVeil.value = this.half.texture; }
  compile(r: THREE.WebGLRenderer, cam: THREE.Camera): Promise<unknown> { this.scene.children = [this.clouds.mesh, this.glow.mesh]; return Promise.all([r.compileAsync(this.scene, cam), this.laid.compile(r)]); }

  /** `open` is the exposure of the flash in seconds. */
  update(f: FrameInput, eye: THREE.Vector3, exposure: number, open: number): void {
    const rows = this.gather(f), S = STRIDE.clouds, n = rows.length / S;
    if (n) {
      this.sun.fill(rows, this.toSun); this.sky.fill(rows, UP);
      const far = new Float64Array(n), order = new Uint32Array(n), out = this.clouds.need(n), a: [number, number] = [0, 0], b: [number, number] = [0, 0];
      for (let i = 0; i < n; i++) { order[i] = i; far[i] = (rows[i * S]! - eye.x) ** 2 + (rows[i * S + 1]! - eye.y) ** 2 + (rows[i * S + 2]! - eye.z) ** 2; }
      order.sort((i, j) => far[j]! - far[i]!);
      for (let k = 0, o = 0; k < n; k++, o += 14) {
        const i = order[k]! * S, x = rows[i]!, y = rows[i + 1]!, z = rows[i + 2]!;
        this.sun.at(x, y, z, a); this.sky.at(x, y, z, b);
        out[o] = x; out[o + 1] = y; out[o + 2] = z; out[o + 3] = rows[i + 9]!;
        for (let q = 0; q < 6; q++) out[o + 4 + q] = rows[i + 3 + q]!;
        out[o + 10] = rows[i + 10]!; out[o + 11] = a[0]; out[o + 12] = a[1]; out[o + 13] = b[0];
      }
    }
    this.clouds.send(n);
    const g = f.glow, G = STRIDE.glow, m = g.length / G, hot = this.glow.need(m);
    for (let i = 0, o = 0; i < g.length; i += G, o += 13) {
      hot[o] = g[i]!; hot[o + 1] = g[i + 1]!; hot[o + 2] = g[i + 2]!; hot[o + 3] = 0;
      for (let q = 0; q < 6; q++) hot[o + 4 + q] = g[i + 3 + q]!;
      const c = this.tone(g[i + 10]!), k = (g[i + 9]! * exposure) / open;
      hot[o + 10] = c.r * k; hot[o + 11] = c.g * k; hot[o + 12] = c.b * k;
    }
    this.glow.send(m);
  }

  /** The clouds, and what little fine blood spray hangs among the grains. */
  private gather(f: FrameInput): Float32Array {
    const S = STRIDE.grains, mist: number[] = [];
    for (let i = 0; i < f.grains.length; i += S) {
      const code = f.grains[i + 5]!, r = f.grains[i + 3]! * 0.45;
      if ((code & 15) !== GRAIN.mist || f.grains[i + 3]! <= 0.004) continue;
      mist.push(f.grains[i]!, f.grains[i + 1]!, f.grains[i + 2]!, r * r, r * r, r * r, 0, 0, 0, f.grains[i + 4]! * 2 * Math.PI * r * r, code >> 4);
    }
    if (!mist.length) return f.clouds;
    const n = f.clouds.length + mist.length;
    if (this.rows.length < n) this.rows = new Float32Array(n * 2);
    this.rows.set(f.clouds); this.rows.set(mist, f.clouds.length);
    return this.rows.subarray(0, n);
  }

  /** Candela for a watt of heat glow at this temperature. */
  private tone(kelvin: number): THREE.Color {
    const k = Math.round(kelvin / 25) * 25;
    let c = this.tones.get(k);
    if (!c) { c = kelvinRGB(k).multiplyScalar(efficacy(k) / (4 * Math.PI)); this.tones.set(k, c); }
    return c;
  }

  /** Lays it over a finished picture. */
  draw(r: THREE.WebGLRenderer, cam: THREE.Camera, into: THREE.WebGLRenderTarget, shutter: number): void {
    const some = [this.clouds.mesh, this.glow.mesh].filter((m) => m.visible);
    this.drawn.uVeiled.value = some.length && this.half ? 1 : 0;
    if (!some.length || !this.half) return;
    this.open.value = shutter;
    this.size.value.set(this.half.width, this.half.height); this.onlyFine.value = 0;
    this.scene.children = some;
    r.setRenderTarget(this.half); r.clear(); r.render(this.scene, cam);
    this.laid.run(r, into);
    if (!this.glow.mesh.visible) return;
    this.size.value.copy(this.out.value); this.onlyFine.value = 1;
    this.scene.children = [this.glow.mesh];
    r.setRenderTarget(into); r.render(this.scene, cam);
  }
}
