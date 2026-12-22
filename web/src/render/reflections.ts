import * as THREE from 'three';
import { Pass, build, depthTexture, glsl, target, u, type Uniforms } from './gl';
import prefilterFs from './glsl/prefilter.frag.glsl?raw';
import { CUBE_FACES } from './flash';

const SIZE = 128, TILE = 128, STEPS = 6;
const WHERE: readonly (readonly [number, number, number])[] = [[-4.3, 1.4, 0.3], [-1.7, 1.4, 2.0], [-0.2, 1.4, -2.2], [2.9, 1.4, -0.9], [3.6, 1.4, 2.2], [4.6, 2.0, -2.8]];

/** How many more there are where places round the shop are drawn. */
const MORE = 8;
/** A place in the street to photograph from, and how far the street is clear round it: x and z from, x and z to. */
export interface StreetProbe { at: THREE.Vector3; clear: THREE.Vector4 }

/** Room reflections, photographed by the renderer itself so that they always match what it draws. */
export class Reflections {
  private readonly cube = new THREE.WebGLCubeRenderTarget(SIZE, { type: THREE.HalfFloatType, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter });
  private readonly rows = WHERE.length + (build.outside ? MORE : 0);
  private readonly atlas = target(TILE * STEPS, TILE * this.rows, [{}]);
  private places = [...WHERE];
  private readonly filter: Pass;
  readonly uniforms: Uniforms = {
    uProbes: u<THREE.Texture | null>(null), uProbePos: u(Array.from({ length: this.rows }, (_, i) => new THREE.Vector4(...(WHERE[i] ?? [0, 0, 0]), 1))), uProbeCount: u(0), uProbeScale: u(1),
    uRoomMin: u(new THREE.Vector3()), uRoomMax: u(new THREE.Vector3()),
  };
  private readonly clear = Array.from({ length: MORE }, () => new THREE.Vector4());
  readonly depth = depthTexture(SIZE, SIZE);
  private exposure = 1;

  constructor() { this.filter = new Pass('probe-prefilter', glsl(prefilterFs), { uCube: u(this.cube.texture), uRoughStep: u(0), uCubeSize: u(SIZE) }); if (build.outside) this.uniforms.uProbeClear = u(this.clear); }

  setStreet(list: readonly StreetProbe[]): void {
    this.places = [...WHERE, ...list.slice(0, MORE).map((p) => p.at.toArray())];
    list.slice(0, MORE).forEach((p, i) => { this.clear[i]!.copy(p.clear); (this.uniforms.uProbePos!.value as THREE.Vector4[])[WHERE.length + i]!.set(p.at.x, p.at.y, p.at.z, 1); });
  }

  setExposure(k: number): void { this.uniforms.uProbeScale!.value = k / this.exposure; }

  /** `shoot` draws the room, or the street, seen from a camera into a face of the cube. */
  capture(r: THREE.WebGLRenderer, exposure: number, shoot: (camera: THREE.PerspectiveCamera, rt: THREE.WebGLCubeRenderTarget, face: number, size: number) => void, street = false): void {
    this.uniforms.uProbeCount!.value = 0;
    this.uniforms.uProbes!.value = null;
    const cam = new THREE.PerspectiveCamera(90, 1, 0.05, build.outside ? 80 : 25), f = this.filter.material.uniforms;
    this.places.forEach((p, row) => {
      if (row >= WHERE.length !== street) return;
      CUBE_FACES.forEach((c, i) => {
        cam.position.set(...p); cam.up.set(c[3], c[4], c[5]); cam.lookAt(p[0] + c[0], p[1] + c[1], p[2] + c[2]); cam.updateMatrixWorld(true);
        // Mipmaps are made when three leaves the last face.
        this.cube.texture.generateMipmaps = i === 5;
        shoot(cam, this.cube, i, SIZE);
      });
      this.atlas.scissorTest = true;
      for (let s = 0; s < STEPS; s++) {
        this.atlas.viewport.set(s * TILE, row * TILE, TILE, TILE); this.atlas.scissor.set(s * TILE, row * TILE, TILE, TILE);
        f.uRoughStep!.value = s / (STEPS - 1);
        this.filter.run(r, this.atlas);
      }
    });
    this.uniforms.uProbes!.value = this.atlas.texture;
    this.uniforms.uProbeCount!.value = this.places.length;
    this.exposure = exposure;
    this.uniforms.uProbeScale!.value = 1;
  }
}
