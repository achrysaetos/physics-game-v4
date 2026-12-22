import * as THREE from 'three';
import { Pass, depthTexture, glsl, target, u, type Uniforms } from './gl';
import prefilterFs from './glsl/prefilter.frag.glsl?raw';
import { CUBE_FACES } from './flash';

const SIZE = 128, TILE = 128, STEPS = 6;
const WHERE: readonly (readonly [number, number, number])[] = [[-4.3, 1.4, 0.3], [-1.7, 1.4, 2.0], [-0.2, 1.4, -2.2], [2.9, 1.4, -0.9], [3.6, 1.4, 2.2], [4.6, 2.0, -2.8]];

/** Room reflections, photographed by the renderer itself so that they always match what it draws. */
export class Reflections {
  private readonly cube = new THREE.WebGLCubeRenderTarget(SIZE, { type: THREE.HalfFloatType, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter });
  private readonly atlas = target(TILE * STEPS, TILE * WHERE.length, [{}]);
  private readonly filter: Pass;
  readonly uniforms: Uniforms = {
    uProbes: u<THREE.Texture | null>(null), uProbePos: u(WHERE.map((p) => new THREE.Vector4(...p, 1))), uProbeCount: u(0), uProbeScale: u(1),
    uRoomMin: u(new THREE.Vector3()), uRoomMax: u(new THREE.Vector3()),
  };
  readonly depth = depthTexture(SIZE, SIZE);
  private exposure = 1;

  constructor() { this.filter = new Pass('probe-prefilter', glsl(prefilterFs), { uCube: u(this.cube.texture), uRoughStep: u(0), uCubeSize: u(SIZE) }); }

  setExposure(k: number): void { this.uniforms.uProbeScale!.value = k / this.exposure; }

  /** `shoot` draws the room seen from a camera into a face of the cube. */
  capture(r: THREE.WebGLRenderer, exposure: number, shoot: (camera: THREE.PerspectiveCamera, rt: THREE.WebGLCubeRenderTarget, face: number, size: number) => void): void {
    this.uniforms.uProbeCount!.value = 0;
    this.uniforms.uProbes!.value = null;
    const cam = new THREE.PerspectiveCamera(90, 1, 0.05, 25), f = this.filter.material.uniforms;
    WHERE.forEach((p, row) => {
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
    this.uniforms.uProbeCount!.value = WHERE.length;
    this.exposure = exposure;
    this.uniforms.uProbeScale!.value = 1;
  }
}
