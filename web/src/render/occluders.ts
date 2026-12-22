import * as THREE from 'three';
import { DataTex, glsl, target, u, type Uniforms } from './gl';
import lightChunk from './glsl/light.glsl?raw';
import occludeVs from './glsl/occlude.vert.glsl?raw';
import occludeFs from './glsl/occlude.frag.glsl?raw';
import { SEGMENTS, STRIDE, type FrameInput, type Segment } from './frame';
import { BODY_CAPSULES, type PersonSpec } from './people';

const WIDTH = 64;
/** A loose thing's capsule in its own frame. */
export interface PropCapsule { a: THREE.Vector3; b: THREE.Vector3; r: number }

/** Soft shade that people and larger props throw on whatever is near them, from capsules. */
export class Occluders {
  private readonly tex = new DataTex(WIDTH, 16);
  private readonly uniform = u<THREE.Texture>(this.tex.texture);
  private readonly mesh: THREE.Mesh;
  private readonly scene = new THREE.Scene();
  private props: (PropCapsule | null)[] = [];
  private specs: (PersonSpec | null)[] = [];
  private readonly camera = new THREE.Camera();

  constructor(light: Uniforms, tex: Uniforms) {
    const g = new THREE.InstancedBufferGeometry();
    const box = new THREE.BoxGeometry(2, 2, 2);
    g.index = box.index; g.setAttribute('position', box.getAttribute('position'));
    this.mesh = new THREE.Mesh(g, new THREE.RawShaderMaterial({
      name: 'occlude', glslVersion: THREE.GLSL3, uniforms: { ...light, ...tex, uCapsules: this.uniform }, side: THREE.BackSide,
      depthTest: false, depthWrite: false, blending: THREE.CustomBlending, blendSrc: THREE.ZeroFactor, blendDst: THREE.SrcColorFactor,
      vertexShader: glsl(occludeVs), fragmentShader: glsl(lightChunk, occludeFs),
    }));
    this.mesh.frustumCulled = false;
    this.scene.matrixWorldAutoUpdate = false;
    this.scene.add(this.mesh);
  }
  setWorld(specs: (PersonSpec | null)[], props: (PropCapsule | null)[]): void { this.specs = specs; this.props = props; }

  update(f: FrameInput): void {
    const S = STRIDE.bodies;
    const rows: { kind: number; index: number; caps: number[] }[] = [];
    f.people.forEach((p, i) => {
      const spec = this.specs[i]; if (!spec) return;
      const at = (s: Segment | 'top'): number[] => {
        const seg = SEGMENTS.indexOf(s === 'top' ? 'head' : s) * 7, b = p.bones;
        const v = new THREE.Vector3(b[seg], b[seg + 1], b[seg + 2]);
        if (s === 'top') { const t = spec.tips.head!, j = spec.joints.head; v.add(new THREE.Vector3(t[0] - j[0], (t[1] - j[1]) * 0.45, t[2] - j[2] + 0.02).applyQuaternion(new THREE.Quaternion(b[seg + 3], b[seg + 4], b[seg + 5], b[seg + 6]))); }
        return v.toArray();
      };
      rows.push({ kind: 2, index: i, caps: BODY_CAPSULES.flatMap(([a, b, ra, rb]) => [...at(a), ra, ...at(b), rb]) });
    });
    const q = new THREE.Quaternion(), v = new THREE.Vector3();
    for (let i = 0; i * S < f.bodies.length; i++) {
      const c = this.props[i]; if (!c) continue;
      const o = i * S + 1, b = f.bodies; q.set(b[o + 3]!, b[o + 4]!, b[o + 5]!, b[o + 6]!);
      const w = (l: THREE.Vector3) => v.copy(l).applyQuaternion(q).add(new THREE.Vector3(b[o], b[o + 1], b[o + 2])).toArray();
      rows.push({ kind: 1, index: i, caps: [...w(c.a), c.r, ...w(c.b), c.r] });
    }
    if (this.tex.ensure(rows.length * WIDTH)) this.uniform.value = this.tex.texture;
    const d = this.tex.data;
    rows.forEach((r, i) => {
      const o = i * WIDTH * 4, n = r.caps.length / 8, lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9]; let big = 0;
      for (let k = 0; k < r.caps.length; k += 4) { for (let a = 0; a < 3; a++) { lo[a] = Math.min(lo[a]!, r.caps[k + a]!); hi[a] = Math.max(hi[a]!, r.caps[k + a]!); } big = Math.max(big, r.caps[k + 3]!); }
      const reach = Math.max(hi[0]! - lo[0]!, hi[1]! - lo[1]!, hi[2]! - lo[2]!) / 2 + Math.min(big * 6, 0.75);
      d.set([(lo[0]! + hi[0]!) / 2, (lo[1]! + hi[1]!) / 2, (lo[2]! + hi[2]!) / 2, reach, n, r.kind, r.index, 0], o);
      d.set(r.caps, o + 8);
    });
    (this.mesh.geometry as THREE.InstancedBufferGeometry).instanceCount = rows.length;
    this.mesh.visible = rows.length > 0;
    this.tex.upload();
  }

  render(r: THREE.WebGLRenderer, rt: ReturnType<typeof target>): void {
    r.setClearColor(0xffffff, 1); r.setRenderTarget(rt); r.clear(true, false, false);
    r.render(this.scene, this.camera);
    r.setClearColor(0x000000, 0);
  }
}
