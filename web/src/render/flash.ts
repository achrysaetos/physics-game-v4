import * as THREE from 'three';
import { glsl, kelvinRGB, u, type Uniforms } from './gl';
import { EVENT, STRIDE, type FrameInput } from './frame';
import type { Batch } from './surfaces';
import { draw } from './sun';
import plumeFs from './glsl/plume.frag.glsl?raw';
import embersVs from './glsl/embers.vert.glsl?raw';
import motesFs from './glsl/motes.frag.glsl?raw';

/** Forward and up of each cube face, as WebGL lays them out. */
export const CUBE_FACES = [
  [1, 0, 0, 0, -1, 0], [-1, 0, 0, 0, -1, 0], [0, 1, 0, 0, 0, 1], [0, -1, 0, 0, 0, -1], [0, 0, 1, 0, -1, 0], [0, 0, -1, 0, -1, 0],
] as const;
/** Light from burning powder: about this many nits for each metre of gas looked through. */
const GAS_NITS_PER_M = 3.6e5;
const SHOT_LIFE = 0.006;
/** Shortest and longest exposure for a flash: at full speed and in slow motion alike the photographer sets the camera so that it lights the room without burning it out. */
const SYNC = [0.0009, 0.0035] as const;

interface Shot { t0: number; pos: THREE.Vector3; dir: THREE.Vector3; seed: number; pressure: number; bore: number; gas: number }

/** Lumens per watt of a black body's whole output. */
function efficacy(kelvin: number): number {
  let y = 0;
  for (let l = 380; l <= 780; l += 10) {
    const m = l * 1e-9, v = Math.exp(-0.5 * ((l - 556) / 44) ** 2);
    y += v * (3.7418e-16 / (m ** 5 * (Math.exp(0.014387769 / (m * kelvin)) - 1))) * 1e-8;
  }
  return (683 * y) / (5.670374e-8 * kelvin ** 4);
}

/** The muzzle flash as a light with real shadows, and as the small burning thing itself. */
export class Flash {
  readonly uniforms: Uniforms;
  readonly casterUniforms: Uniforms;
  private readonly cube = new THREE.WebGLCubeRenderTarget(768, { type: THREE.HalfFloatType, format: THREE.RedFormat, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter, generateMipmaps: false });
  private readonly camera = new THREE.PerspectiveCamera(90, 1, 0.012, 20);
  private readonly scene = new THREE.Scene();
  private shots: Shot[] = [];
  readonly plume: THREE.Mesh;
  readonly embers: THREE.Mesh;
  private readonly gas: Uniforms;
  lit = false;

  constructor(light: Uniforms, tex: Uniforms, outSize: THREE.IUniform<THREE.Vector2>) {
    this.uniforms = { uFlashDistance: u(this.cube.texture), uFlashPos: u(new THREE.Vector3()), uFlashDir: u(new THREE.Vector3(1, 0, 0)), uFlashI: u(new THREE.Vector3()), uFlashSize: u(0.018) };
    this.casterUniforms = { uShadowViewProj: u(new THREE.Matrix4()), uLightPos: this.uniforms.uFlashPos! };
    this.scene.matrixWorldAutoUpdate = false;
    this.gas = {
      uPlumePos: u(new THREE.Vector3()), uPlumeDir: u(new THREE.Vector3(0, 0, 1)), uPlume: u(new THREE.Vector4()), uPlumeShape: u(new THREE.Vector4()),
      uPlumeGlow: u(new THREE.Vector3()), uSparks: u(0), uOutSize: outSize,
    };
    const uniforms = { ...light, ...tex, ...this.gas };
    const params = { glslVersion: THREE.GLSL3, uniforms, depthTest: false, depthWrite: false, blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor } as const;
    const vs = glsl(`in vec3 position; uniform vec3 uPlumePos, uPlumeDir; uniform vec4 uPlumeShape; out vec3 vWorld;
      void main() { vec3 q = position * vec3(uPlumeShape.yy * 1.5, uPlumeShape.x * 0.52) + vec3(0.0, 0.0, uPlumeShape.x * 0.5);
        vWorld = uPlumePos + basisFrom(uPlumeDir) * q; gl_Position = uViewProjNJ * vec4(vWorld, 1.0); }`);
    this.plume = new THREE.Mesh(new THREE.BoxGeometry(2, 2, 2), new THREE.RawShaderMaterial({ name: 'plume', ...params, blendDst: THREE.OneMinusSrcAlphaFactor, side: THREE.BackSide, vertexShader: vs, fragmentShader: glsl(plumeFs) }));
    const quad = new THREE.InstancedBufferGeometry();
    quad.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3));
    quad.setIndex([0, 1, 2, 0, 2, 3]);
    quad.instanceCount = 90;
    this.embers = new THREE.Mesh(quad, new THREE.RawShaderMaterial({ name: 'embers', ...params, side: THREE.DoubleSide, vertexShader: glsl(embersVs), fragmentShader: glsl(motesFs) }));
    for (const m of [this.plume, this.embers]) m.frustumCulled = false;
  }

  /** Reads this frame's light and shots. Shots are kept by world time, so a rewind forgets the later ones. */
  update(f: FrameInput, exposure: number, shutter: number): void {
    const E = STRIDE.events, open = THREE.MathUtils.clamp(f.dt * shutter, ...SYNC);
    this.shots = this.shots.filter((s) => s.t0 <= f.time && f.time - f.dt - s.t0 < SHOT_LIFE);
    for (let o = 0; o < f.events.length; o += E) {
      if (f.events[o] !== EVENT.muzzle) continue;
      const e = f.events, t0 = f.time - f.dt + e[o + 1]!;
      if (this.shots.some((s) => Math.abs(s.t0 - t0) < 1e-6)) continue;
      const kind = e[o + 12]!;
      const raw = Math.abs(Math.sin(t0 * 7919.13 + e[o + 6]! * 104.7 + e[o + 7]! * 57.3) * 43758.5453);
      this.shots.push({
        t0, pos: new THREE.Vector3(e[o + 6]!, e[o + 7]!, e[o + 8]!), dir: new THREE.Vector3(e[o + 9]!, e[o + 10]!, e[o + 11]!).normalize(),
        seed: raw - Math.floor(raw), pressure: e[o + 13]!, gas: e[o + 14]!, bore: kind === 0 ? 0.0045 : kind === 1 ? 0.0028 : 0.0093,
      });
    }
    let energy = 0, temp = 0; const pos = new THREE.Vector3(), dir = new THREE.Vector3();
    for (let o = 0; o < f.light.length; o += STRIDE.light) {
      const l = f.light, q = l[o + 6]!;
      energy += q; temp += q * l[o + 7]!;
      pos.addScaledVector(new THREE.Vector3(l[o]!, l[o + 1]!, l[o + 2]!), q);
      dir.addScaledVector(new THREE.Vector3(l[o + 3]!, l[o + 4]!, l[o + 5]!), q);
    }
    this.lit = energy > 0;
    if (this.lit) {
      temp /= energy; pos.divideScalar(energy); dir.normalize();
      const c = kelvinRGB(temp), I = ((energy * efficacy(temp)) / (4 * Math.PI) / open) * exposure;
      (this.uniforms.uFlashI!.value as THREE.Vector3).set(c.r * I, c.g * I, c.b * I);
      (this.uniforms.uFlashDir!.value as THREE.Vector3).copy(dir);
      (this.uniforms.uFlashPos!.value as THREE.Vector3).copy(pos).addScaledVector(dir, 0.035);
    }
    const shot = this.shots.at(-1);
    const a0 = shot ? Math.max(f.time - f.dt - shot.t0, 0) : 0, a1 = shot ? Math.min(f.time - shot.t0, SHOT_LIFE) : 0;
    const live = !!shot && a1 > a0;
    this.plume.visible = this.embers.visible = live;
    if (shot && live) {
      const h = (n: number) => { const x = Math.sin(shot.seed * 311.7 + n * 74.7) * 43758.5453; return x - Math.floor(x); };
      const size = Math.cbrt(Math.max(shot.gas, 1e-5) / 3.5e-4);
      (this.gas.uPlumePos!.value as THREE.Vector3).copy(shot.pos);
      (this.gas.uPlumeDir!.value as THREE.Vector3).copy(shot.dir);
      (this.gas.uPlume!.value as THREE.Vector4).set(a0, a1, shot.seed, shot.bore);
      (this.gas.uPlumeShape!.value as THREE.Vector4).set((0.13 + 0.15 * h(1)) * size, (0.032 + 0.03 * h(2)) * size, 0.25 + 1.1 * h(3) ** 1.5, Math.sqrt(Math.max(shot.pressure, 1e6) / 101325));
      // A pistol throws a few unburnt grains on some shots; the longer and wider the bore, the more.
      const [most, some] = shot.bore < 0.004 ? [40, 0.8] : shot.bore < 0.006 ? [9, 0.45] : [90, 1];
      this.gas.uSparks!.value = h(4) < some ? Math.ceil(most * (h(4) / some) ** 1.6) : 0;
      const g = GAS_NITS_PER_M * exposure * ((a1 - a0) / THREE.MathUtils.clamp(f.dt * shutter, 3e-4, SYNC[1]));
      (this.gas.uPlumeGlow!.value as THREE.Vector3).setScalar(g);
    }
  }

  renderShadow(r: THREE.WebGLRenderer, batches: readonly Batch[]): void {
    const p = this.uniforms.uFlashPos!.value as THREE.Vector3, vp = this.casterUniforms.uShadowViewProj!.value as THREE.Matrix4, cam = this.camera;
    r.setClearColor(0xffffff, 1);
    CUBE_FACES.forEach((f, i) => {
      cam.position.copy(p); cam.up.set(f[3], f[4], f[5]);
      cam.lookAt(p.x + f[0], p.y + f[1], p.z + f[2]);
      cam.updateMatrixWorld(true);
      vp.multiplyMatrices(cam.projectionMatrix, cam.matrixWorldInverse);
      r.setRenderTarget(this.cube, i);
      draw(r, this.scene, cam, this.cube, batches, (b) => b.cube, true, i);
    });
    r.setClearColor(0x000000, 0);
  }
}
