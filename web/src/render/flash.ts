import * as THREE from 'three';
import { build, efficacy, kelvinRGB, u, type Uniforms } from './gl';
import { STRIDE, type FrameInput } from './frame';
import type { Batch } from './surfaces';
import { draw } from './sun';

/** Forward and up of each cube face, as WebGL lays them out. */
export const CUBE_FACES = [
  [1, 0, 0, 0, -1, 0], [-1, 0, 0, 0, -1, 0], [0, 1, 0, 0, 0, 1], [0, -1, 0, 0, 0, -1], [0, 0, 1, 0, -1, 0], [0, 0, -1, 0, -1, 0],
] as const;
/** Shortest and longest exposure for a flash: at full speed and in slow motion alike the photographer sets the camera so that it lights the room without burning it out. */
const SYNC = [0.0009, 0.0035] as const;

/** How far it is to what the flash does not meet: outdoors there is no wall behind everything. */
const OPEN = new THREE.Color(1e5, 1e5, 1e5);

/** The muzzle flash as a light with real shadows. `Veil` draws the burning gas itself. */
export class Flash {
  readonly uniforms: Uniforms;
  readonly casterUniforms: Uniforms;
  private readonly cube = new THREE.WebGLCubeRenderTarget(768, { type: THREE.HalfFloatType, format: THREE.RedFormat, minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter, generateMipmaps: false });
  private readonly camera = new THREE.PerspectiveCamera(90, 1, 0.012, 20);
  private readonly scene = new THREE.Scene();
  lit = false;
  /** Seconds of exposure the light of this frame is spread over. */
  open = SYNC[1] as number;

  constructor() {
    this.uniforms = { uFlashDistance: u(this.cube.texture), uFlashPos: u(new THREE.Vector3()), uFlashDir: u(new THREE.Vector3(1, 0, 0)), uFlashI: u(new THREE.Vector3()), uFlashSize: u(0.018) };
    this.casterUniforms = { uShadowViewProj: u(new THREE.Matrix4()), uLightPos: this.uniforms.uFlashPos! };
    this.scene.matrixWorldAutoUpdate = false;
  }

  /** Reads this frame's light. */
  update(f: FrameInput, exposure: number, shutter: number): void {
    const S = STRIDE.light, U = this.uniforms, at = new THREE.Vector3(), pos = new THREE.Vector3(), dir = new THREE.Vector3(), color = new THREE.Vector3();
    this.open = THREE.MathUtils.clamp(f.dt * shutter, ...SYNC);
    let lm = 0, far = 0;
    for (let o = 0; o < f.light.length; o += S) {
      const l = f.light, k = l[o + 7]!, q = l[o + 6]! * efficacy(k), c = kelvinRGB(k);
      lm += q; color.addScaledVector(at.set(c.r, c.g, c.b), q);
      dir.addScaledVector(at.fromArray(l, o + 3), q); pos.addScaledVector(at.fromArray(l, o), q);
      far += l[o + 8]! * q;
    }
    this.lit = lm > 0;
    if (!this.lit) return;
    (U.uFlashI!.value as THREE.Vector3).copy(color).multiplyScalar(exposure / (4 * Math.PI) / this.open);
    (U.uFlashDir!.value as THREE.Vector3).copy(dir).normalize();
    (U.uFlashPos!.value as THREE.Vector3).copy(pos).divideScalar(lm);
    U.uFlashSize!.value = THREE.MathUtils.clamp(1.6 * (far / lm), 0.008, 0.07);
  }

  renderShadow(r: THREE.WebGLRenderer, batches: readonly Batch[]): void {
    const p = this.uniforms.uFlashPos!.value as THREE.Vector3, vp = this.casterUniforms.uShadowViewProj!.value as THREE.Matrix4, cam = this.camera;
    r.setClearColor(build.outside ? OPEN : 0xffffff, 1);
    CUBE_FACES.forEach((f, i) => {
      cam.position.copy(p); cam.up.set(f[3], f[4], f[5]);
      cam.lookAt(p.x + f[0], p.y + f[1], p.z + f[2]);
      cam.updateMatrixWorld(true);
      vp.multiplyMatrices(cam.projectionMatrix, cam.matrixWorldInverse);
      r.setRenderTarget(this.cube, i);
      draw(r, this.scene, cam, this.cube, batches, (b) => b.cube, true, i, 0.003);
    });
    r.setClearColor(0x000000, 0);
  }
}
