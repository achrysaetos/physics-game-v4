import * as THREE from 'three';
import { Pass, glsl, target, u } from './gl';
import { SEGMENTS, STRIDE, type FrameInput } from './frame';
import type { PersonSpec } from './people';
import mapFs from './glsl/bloodmap.frag.glsl?raw';
import dilateFs from './glsl/blooddilate.frag.glsl?raw';
import stepFs from './glsl/blood.frag.glsl?raw';

const SIZE = 768, STEP = 1 / 30, MOST = 12;
export interface BloodMesh { geometry: THREE.BufferGeometry; tile: readonly [number, number, number]; skin: boolean }
/** Where a wound opens on what the person wears, in rest space, and which way that faces. */
interface Seat { at: THREE.Vector3; out: THREE.Vector3 }
interface Sheet { map: THREE.WebGLRenderTarget; now: THREE.WebGLRenderTarget | null; time: number; lost: Map<number, number>; seats: Map<number, Seat>; meshes: BloodMesh[]; uniform: THREE.IUniform<THREE.Texture | null>; drawn: boolean }

/** Blood on people, painted into one sheet a person. It can be thrown away and grown again from the wounds alone. */
export class Blood {
  private readonly sheets = new Map<number, Sheet>();
  private spare: THREE.WebGLRenderTarget | null = null;
  private readonly step: Pass;
  private readonly dilate: Pass;
  private readonly unwrap: THREE.RawShaderMaterial;
  private readonly scene = new THREE.Scene();
  private specs: (PersonSpec | null)[] = [];

  constructor(bones: THREE.IUniform<THREE.Texture | null>, private readonly blank: THREE.Texture) {
    this.step = new Pass('blood', glsl(stepFs), {
      uBones: bones, uState: u(null), uPos: u(null), uNrm: u(null), uPerson: u(0), uWoundCount: u(0), uStep: u(STEP),
      uWoundA: u(Array.from({ length: MOST }, () => new THREE.Vector4())), uWoundB: u(Array.from({ length: MOST }, () => new THREE.Vector4())),
      uWoundN: u(Array.from({ length: MOST }, () => new THREE.Vector3())),
    });
    this.dilate = new Pass('blood-dilate', glsl(dilateFs), { uPos: u(null), uNrm: u(null) });
    this.unwrap = new THREE.RawShaderMaterial({
      name: 'blood-map', glslVersion: THREE.GLSL3, side: THREE.DoubleSide, depthTest: false, depthWrite: false, blending: THREE.NoBlending, uniforms: { uTile: u(new THREE.Vector3()), uSkin: u(0) },
      vertexShader: glsl(`in vec3 position; in vec3 normal; in vec2 uv; in vec4 skinIndex; in vec4 skinWeight; uniform vec3 uTile; out vec3 vRest; out vec3 vN; flat out float vBone;
        void main() { vRest = position; vN = normal; int k = skinWeight.x >= skinWeight.y ? (skinWeight.x >= skinWeight.z ? 0 : 2) : (skinWeight.y >= skinWeight.z ? 1 : 2);
          vBone = floor(skinIndex[k] + 0.5); gl_Position = vec4((uTile.xy + fract(uv * 0.99999) * uTile.z) * 2.0 - 1.0, 0.0, 1.0); }`),
      fragmentShader: glsl(mapFs),
    });
    this.scene.matrixWorldAutoUpdate = false;
  }

  uniform(person: number): THREE.IUniform<THREE.Texture | null> { return this.sheet(person).uniform; }
  private sheet(person: number): Sheet {
    let s = this.sheets.get(person);
    if (!s) this.sheets.set(person, (s = { map: target(4, 4, [{}, {}]), now: null, time: -1, lost: new Map(), seats: new Map(), meshes: [], uniform: u<THREE.Texture | null>(this.blank), drawn: false }));
    return s;
  }
  setPeople(specs: (PersonSpec | null)[], meshes: Map<number, BloodMesh[]>): void {
    this.specs = specs;
    for (const [p, list] of meshes) { const s = this.sheet(p); s.meshes = list; s.drawn = false; s.time = -1; }
  }

  private unwrapPerson(r: THREE.WebGLRenderer, s: Sheet): void {
    const near = THREE.NearestFilter, raw = target(SIZE, SIZE, [{ type: THREE.FloatType, filter: near }, { filter: near }]);
    s.map.dispose(); s.map = target(SIZE, SIZE, [{ type: THREE.FloatType, filter: near }, { filter: near }]);
    r.setRenderTarget(raw); r.clear(true, false, false);
    for (const m of s.meshes) {
      const mesh = new THREE.Mesh(m.geometry, this.unwrap); mesh.frustumCulled = false;
      (this.unwrap.uniforms.uTile!.value as THREE.Vector3).set(...m.tile); this.unwrap.uniforms.uSkin!.value = m.skin ? 1 : 0;
      this.scene.children = [mesh];
      r.setRenderTarget(raw); r.render(this.scene, new THREE.Camera());
    }
    this.dilate.material.uniforms.uPos!.value = raw.textures[0]; this.dilate.material.uniforms.uNrm!.value = raw.textures[1];
    this.dilate.run(r, s.map);
    raw.dispose(); s.drawn = true;
  }

  update(r: THREE.WebGLRenderer, f: FrameInput): void {
    f.people.forEach((p, person) => {
      const w = p.wounds, s = this.sheet(person), spec = this.specs[person], S = STRIDE.wounds, n = w ? w.length / S : 0;
      if (!w || !n || !spec || !s.meshes.length) { if (s.now) { s.now.dispose(); s.now = null; s.uniform.value = this.blank; s.time = -1; s.lost.clear(); s.seats.clear(); } return; }
      if (!s.drawn) this.unwrapPerson(r, s);
      let oldest = 0;
      for (let i = 0; i < n; i++) oldest = Math.max(oldest, w[i * S + 6]!);
      if (!s.now || f.time < s.time - 1e-6) {
        s.now ??= target(SIZE, SIZE, [{}]);
        r.setRenderTarget(s.now); r.clear(true, false, false);
        s.lost.clear(); s.seats.clear(); s.time = f.time - oldest - STEP;
      }
      const behind = f.time - s.time, steps = Math.min(Math.floor(behind / STEP), behind > 1 ? 90 : 4);
      if (steps < 1) return;
      const dt = Math.max(behind / steps, STEP), U = this.step.material.uniforms;
      const A = U.uWoundA!.value as THREE.Vector4[], B = U.uWoundB!.value as THREE.Vector4[], N = U.uWoundN!.value as THREE.Vector3[], count = Math.min(n, MOST);
      for (let i = 0; i < count; i++) {
        const o = i * S, j = spec.joints[SEGMENTS[w[o]!]!], lost = w[o + 5]!;
        let seat = s.seats.get(i);
        if (!seat) s.seats.set(i, (seat = seatOf(s.meshes, new THREE.Vector3(j[0] + w[o + 1]!, j[1] + w[o + 2]!, j[2] + w[o + 3]!))));
        A[i]!.set(seat.at.x, seat.at.y, seat.at.z, w[o + 4]!); N[i]!.copy(seat.out);
        B[i]!.set(Math.max(lost - (s.lost.get(i) ?? 0), 0) / steps, w[o + 7]!, lost, 0);
        s.lost.set(i, lost);
      }
      U.uPerson!.value = person; U.uWoundCount!.value = count; U.uStep!.value = Math.min(dt, 0.25);
      U.uPos!.value = s.map.textures[0]; U.uNrm!.value = s.map.textures[1];
      this.spare ??= target(SIZE, SIZE, [{}]);
      for (let k = 0; k < steps; k++) {
        U.uState!.value = s.now!.texture;
        this.step.run(r, this.spare);
        [s.now, this.spare] = [this.spare, s.now!];
      }
      s.uniform.value = s.now!.texture;
      s.time += steps * dt;
    });
  }
}

/** The simulation wounds a simpler body than the one on screen, so its wounds lie up to a few centimetres under the cloth. */
function seatOf(meshes: readonly BloodMesh[], wound: THREE.Vector3): Seat {
  const v = new THREE.Vector3(), near = meshes.map(({ geometry }) => {
    const pos = geometry.getAttribute('position'); let best = -1, d = 0.06 ** 2;
    for (let i = 0; i < pos.count; i++) { const e = v.fromBufferAttribute(pos, i).distanceToSquared(wound); if (e < d) { d = e; best = i; } }
    return { geometry, best, d };
  }).filter((m) => m.best >= 0).sort((a, b) => a.d - b.d);
  if (!near.length) return { at: wound, out: new THREE.Vector3() };
  const out = new THREE.Vector3().fromBufferAttribute(near[0]!.geometry.getAttribute('normal'), near[0]!.best).normalize();
  const lift = Math.max(...near.map((m) => v.fromBufferAttribute(m.geometry.getAttribute('position'), m.best).sub(wound).dot(out)));
  return { at: wound.clone().addScaledVector(out, lift), out };
}
