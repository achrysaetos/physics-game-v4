import * as THREE from 'three';
import { glsl, u, type Uniforms } from './gl';
import type { FrameInput } from './frame';
import holdChunk from './glsl/hold.glsl?raw';
import lightChunk from './glsl/light.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import lensVs from './glsl/lens.vert.glsl?raw';
import lensFs from './glsl/lens.frag.glsl?raw';

interface Lens { mesh: THREE.Mesh; at: THREE.Vector3; turn: THREE.Vector4 }

/** The panes of the sights on guns, drawn over the finished picture, with the dot that floats in them. */
export class Lenses {
  private readonly lenses = new Map<string, Lens[]>();
  private panes: ReadonlyMap<string, THREE.BufferGeometry> = new Map();
  private light: Uniforms = {};

  /** `panes` by the id of their gun. `light` holds everything the light and probe chunks read. */
  set(panes: ReadonlyMap<string, THREE.BufferGeometry>, light: Uniforms): void {
    this.lenses.clear(); this.panes = panes; this.light = light;
  }

  /** What to draw for the guns of this frame. */
  update(f: FrameInput): THREE.Mesh[] {
    const used = new Map<string, number>(), out: THREE.Mesh[] = [];
    f.guns.forEach((g, i) => {
      const id = f.world.guns[i]!.id, geometry = this.panes.get(id);
      if (!geometry || g.subarray(3, 7).every((x) => x === 0)) return;
      const list = this.lenses.get(id) ?? [], k = used.get(id) ?? 0, lens = (list[k] ??= this.make(geometry));
      this.lenses.set(id, list); used.set(id, k + 1);
      lens.at.fromArray(g, 0); lens.turn.fromArray(g, 3);
      out.push(lens.mesh);
    });
    return out;
  }

  private make(geometry: THREE.BufferGeometry): Lens {
    geometry.computeBoundingBox();
    const { min, max } = geometry.boundingBox!, at = new THREE.Vector3(), turn = new THREE.Vector4();
    const mesh = new THREE.Mesh(geometry, new THREE.RawShaderMaterial({
      name: 'lens', glslVersion: THREE.GLSL3, depthTest: false, depthWrite: false,
      uniforms: { ...this.light, uPos: u(at), uQuat: u(turn), uMiddle: u((min.z + max.z) / 2) },
      blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcAlphaFactor,
      vertexShader: glsl(lensVs), fragmentShader: glsl(lightChunk, probesChunk, holdChunk, lensFs),
    }));
    mesh.matrixAutoUpdate = mesh.frustumCulled = false;
    return { mesh, at, turn };
  }
}
