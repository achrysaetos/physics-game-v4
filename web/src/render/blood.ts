import * as THREE from 'three';
import { DataTex, Pass, glsl, target, u } from './gl';
import { SEGMENTS, STRIDE, type FrameInput, type Vec3 } from './frame';
import type { PersonSpec } from './people';
import woundsChunk from './glsl/wounds.glsl?raw';
import mapVs from './glsl/bloodmap.vert.glsl?raw';
import mapFs from './glsl/bloodmap.frag.glsl?raw';
import stepFs from './glsl/blood.frag.glsl?raw';

// As in wounds.glsl.
const GRID = 4, TEXELS = 192, MOST = 12, ROW = 64;
/** The state goes to the second atlas and back, so moments come in pairs. */
const PAIR = 1 / 60, LONGEST = 120;
const PALM = 2;
export interface BloodMesh { geometry: THREE.BufferGeometry; skin: boolean }
/** The patch of body round one wound. */
interface Patch { person: number; seed: number; seg: number; place: readonly number[]; time: number; lost: number; used: number }

const at = new THREE.Vector3(), out = new THREE.Vector3(), up = new THREE.Vector3(), radial = new THREE.Vector3(), centre = new THREE.Vector3();
const start = (spec: PersonSpec, seg: number): Vec3 => spec.joints[SEGMENTS[seg]!];
/** The line a limb is unrolled round, for segments that are round enough. */
function axis(spec: PersonSpec, seg: number): readonly [Vec3, Vec3] | null {
  const name = SEGMENTS[seg]!, s = name.slice(-1);
  if (/^(uarm|farm)/.test(name)) return [spec.joints[`uarm_${s}` as 'uarm_l'], spec.joints[`hand_${s}` as 'hand_l']];
  if (/^(thigh|shank)/.test(name)) return [spec.joints[`thigh_${s}` as 'thigh_l'], spec.joints[`foot_${s}` as 'foot_l']];
  if (/^(pelvis|abdomen|thorax|chest|neck|head)/.test(name)) { const j = start(spec, seg); return [[j[0], 0, j[2]], [j[0], -1, j[2]]]; }
  return null;
}

/** Blood on people, a patch round each wound. It can be thrown away and grown again from the wounds alone. */
export class Blood {
  private readonly now = target(GRID * TEXELS, GRID * TEXELS, [{}]);
  private readonly next = target(GRID * TEXELS, GRID * TEXELS, [{}]);
  private readonly map = target(GRID * TEXELS, GRID * TEXELS, [{ filter: THREE.NearestFilter }], true);
  private readonly table = new DataTex(ROW, 4);
  /** What the surfaces of people read. */
  readonly uniforms = { uBlood: u<THREE.Texture>(this.now.texture), uWounds: u<THREE.Texture>(this.table.texture) };
  private readonly patches = new Map<number, Patch>();
  private readonly step: Pass;
  private readonly unwrap: THREE.RawShaderMaterial;
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.Camera();
  private specs: (PersonSpec | null)[] = [];
  private meshes = new Map<number, BloodMesh[]>();
  private bare = true;

  constructor(bones: THREE.IUniform<THREE.Texture | null>) {
    const uWounds = this.uniforms.uWounds;
    this.step = new Pass('blood', glsl(woundsChunk, stepFs), {
      uBones: bones, uWounds, uState: u(null), uMap: u(this.map.texture), uPerson: u(0), uWhich: u(0), uOrigin: u(new THREE.Vector2()), uStep: u(0), uInflow: u(0),
    });
    this.unwrap = new THREE.RawShaderMaterial({
      name: 'blood-map', glslVersion: THREE.GLSL3, side: THREE.DoubleSide, blending: THREE.NoBlending, uniforms: { uWounds, uPerson: u(0), uWhich: u(0), uSkin: u(0) },
      vertexShader: glsl(woundsChunk, mapVs), fragmentShader: glsl(woundsChunk, mapFs),
    });
    this.scene.matrixWorldAutoUpdate = false;
  }

  setPeople(specs: (PersonSpec | null)[], meshes: Map<number, BloodMesh[]>): void {
    this.specs = specs; this.meshes = meshes;
    if (this.table.ensure(Math.max(specs.length, 1) * ROW)) this.uniforms.uWounds.value = this.table.texture;
    this.forget();
  }

  /** Everybody is unhurt again. */
  forget(): void { this.patches.clear(); this.table.data.fill(0); this.table.upload(); this.bare = true; }

  /** The patch of a wound: its own, a free one, or the one that was looked after longest ago. */
  private patch(person: number, w: ArrayLike<number>, k: number, time: number): readonly [number, boolean] {
    // Another shot after winding back can draw the same seed.
    const seed = w[k + 7]!, seg = w[k]!, place = [w[k + 1]!, w[k + 2]!, w[k + 3]!];
    let pick = 0, oldest = Infinity;
    for (let i = 0; i < GRID * GRID; i++) {
      const p = this.patches.get(i);
      if (p && p.person === person && p.seed === seed && p.seg === seg && place.every((v, j) => Math.abs(v - p.place[j]!) < 0.01)) return [i, false];
      const used = p ? p.used : -Infinity;
      if (used < oldest) { oldest = used; pick = i; }
    }
    this.patches.set(pick, { person, seed, seg, place, time, lost: 0, used: 0 });
    return [pick, true];
  }

  /** One line of the table. */
  private describe(o: number, spec: PersonSpec, w: ArrayLike<number>, k: number, patch: number): void {
    const seg = w[k]!, j = start(spec, seg), d = this.table.data, kind = w[k + 11]!;
    at.set(j[0] + w[k + 1]!, j[1] + w[k + 2]!, j[2] + w[k + 3]!);
    out.set(w[k + 8]!, w[k + 9]!, w[k + 10]!).normalize();
    const line = kind === PALM ? null : axis(spec, seg);
    let limb = 0, stretch = 1;
    if (line) {
      centre.set(...line[0]); up.set(line[0][0] - line[1][0], line[0][1] - line[1][1], line[0][2] - line[1][2]).normalize();
      radial.copy(at).sub(centre).addScaledVector(up, -radial.dot(up)); limb = Math.max(radial.length(), 0.03); radial.normalize();
      out.addScaledVector(up, -out.dot(up)).normalize();
      stretch = 1 / THREE.MathUtils.clamp(radial.dot(out), 0.5, 1); out.copy(radial);
    } else {
      up.set(0, 1, 0); if (Math.abs(out.y) > 0.8) up.set(0, 0, 1);
      up.addScaledVector(out, -out.dot(up)).normalize();
    }
    d.set([at.x, at.y, at.z, w[k + 4]!, up.x, up.y, up.z, limb, out.x, out.y, out.z, stretch, patch, w[k + 7]!, kind, seg], o);
  }

  private frame(rt: THREE.WebGLRenderTarget, i: number): THREE.WebGLRenderTarget {
    const x = (i % GRID) * TEXELS, y = Math.floor(i / GRID) * TEXELS;
    rt.viewport.set(x, y, TEXELS, TEXELS); rt.scissor.set(x, y, TEXELS, TEXELS); rt.scissorTest = true;
    return rt;
  }

  update(r: THREE.WebGLRenderer, f: FrameInput): void {
    const S = STRIDE.wounds, d = this.table.data, todo: { person: number; which: number; patch: number; fresh: boolean; lost: number; age: number }[] = [];
    if (this.bare && !f.people.some((p) => p.wounds?.length)) return;
    f.people.forEach((p, person) => {
      const w = p.wounds, spec = this.specs[person], n = w && spec && this.meshes.get(person)?.length ? Math.min(w.length / S, MOST) : 0;
      if (person * ROW * 4 >= d.length) return;
      d[person * ROW * 4] = n;
      for (let which = 0; which < n; which++) {
        const k = which * S, [patch, fresh] = this.patch(person, w!, k, f.time);
        this.patches.get(patch)!.used = f.time;
        this.describe((person * ROW + 1 + which * 4) * 4, spec!, w!, k, patch);
        todo.push({ person, which, patch, fresh, lost: w![k + 5]!, age: w![k + 6]! });
      }
    });
    this.bare = todo.length === 0;
    this.table.upload();
    const U = this.step.material.uniforms, M = this.unwrap.uniforms, flowing: { t: (typeof todo)[number]; steps: number; step: number; inflow: number }[] = [];
    for (const t of todo) {
      const p = this.patches.get(t.patch)!;
      if (t.fresh) {
        M.uPerson!.value = t.person; M.uWhich!.value = t.which;
        r.setRenderTarget(this.frame(this.map, t.patch)); r.clear(true, true, false);
        for (const m of this.meshes.get(t.person)!) {
          const mesh = new THREE.Mesh(m.geometry, this.unwrap); mesh.frustumCulled = false;
          M.uSkin!.value = m.skin ? 1 : 0; this.unwrap.uniformsNeedUpdate = true;
          this.scene.children = [mesh]; r.render(this.scene, this.camera);
        }
      }
      // Going back, it is grown again once it is a tenth of its age too old, not for every picture.
      if (t.fresh || f.time < p.time - 0.1 * t.age - 1e-6) {
        r.setRenderTarget(this.frame(this.now, t.patch)); r.clear(true, false, false);
        p.time = f.time - t.age; p.lost = 0;
      }
      const behind = f.time - p.time, pairs = Math.min(Math.floor(behind / PAIR + 1e-3), LONGEST);
      if (pairs < 1) continue;
      const long = pairs === LONGEST ? behind / LONGEST : PAIR;
      flowing.push({ t, steps: pairs * 2, step: long / 2, inflow: Math.max(t.lost - p.lost, 0) / (pairs * 2) });
      p.time += pairs * long; p.lost = t.lost;
    }
    // Every wound takes its step before any takes the next, because turning from one texture to the other is what costs.
    for (let k = 0, most = Math.max(0, ...flowing.map((w) => w.steps)); k < most; k++) for (const { t, steps, step, inflow } of flowing) {
      if (k >= steps) continue;
      const [from, to] = k % 2 ? [this.next, this.now] : [this.now, this.next];
      U.uPerson!.value = t.person; U.uWhich!.value = t.which; U.uStep!.value = step; U.uInflow!.value = inflow; U.uState!.value = from.texture;
      (U.uOrigin!.value as THREE.Vector2).set((t.patch % GRID) * TEXELS, Math.floor(t.patch / GRID) * TEXELS);
      this.step.run(r, this.frame(to, t.patch));
    }
  }
}
