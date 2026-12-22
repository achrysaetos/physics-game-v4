import * as THREE from 'three';
import type { House } from './area';
import type { RoomSpec } from './frame';
import { depthTexture, target, u, type Uniforms } from './gl';
import { SunShadow, draw } from './sun';
import type { Batch } from './surfaces';

/** Of the coarse map of everything. */
const FAR = [1024, 512] as const;
/** How high above the street the fine map still holds the light, and metres between the points that look for it. */
const TALL = 6, STEP = 0.4;

/** The sun outdoors: a fine map of the light that comes down between the houses, and a coarse one of the whole place. */
export class StreetSun {
  /** What shaders read beside the shop's own. */
  readonly uniforms: Uniforms;
  private readonly fine = new SunShadow();
  private readonly depth = depthTexture(...FAR, THREE.UnsignedShortType);
  private readonly rt = target(...FAR, [{ type: THREE.UnsignedByteType, format: THREE.RedFormat }], this.depth);
  private readonly camera = new THREE.OrthographicCamera();
  private readonly scene = new THREE.Scene();
  private readonly toFar = new THREE.Matrix4();
  private drawn = false;

  constructor(private readonly shop: SunShadow) {
    this.uniforms = { uGlassMatrix: u(shop.matrix), uGlassScale: u(shop.scale), uSunFar: u(this.depth), uFarMatrix: u(this.toFar) };
    this.scene.matrixWorldAutoUpdate = false;
  }

  /** `all` holds the area and the shop. The shop's map then also takes in what stands before its windows. */
  fit(room: RoomSpec, houses: readonly Pick<House, 'box' | 'ring'>[], all: THREE.Box3): void {
    const { right, up, dir } = this.shop, travel = dir.clone().negate(), at = (p: THREE.Vector3) => new THREE.Vector3(p.dot(right), p.dot(up), p.dot(travel));
    const whole = new THREE.Box3(), lit = new THREE.Box3(), face = new THREE.Vector3();
    for (const x of [all.min.x, all.max.x]) for (const y of [all.min.y, all.max.y]) for (const z of [all.min.z, all.max.z]) whole.expandByPoint(at(new THREE.Vector3(x, y, z)));
    whole.expandByScalar(0.1);
    for (let y = 0; y <= TALL; y += TALL / 3) for (let x = all.min.x; x <= all.max.x; x += STEP) for (let z = all.min.z; z <= all.max.z; z += STEP) {
      const p = new THREE.Vector3(x, y, z);
      if (!houses.some((h) => blocks(h, p, dir, face) < Infinity)) lit.expandByPoint(at(p));
    }
    this.fine.fit(room); this.drawn = false;
    set(this.fine, new THREE.Box3(new THREE.Vector3(lit.min.x - 0.3, lit.min.y - 0.3, whole.min.z), new THREE.Vector3(lit.max.x + 0.3, lit.max.y + 0.3, whole.max.z)), travel);
    const o = this.shop.viewProj.elements, s = this.shop.scale, lo = -(o[12]! + 1) / 2 / s.x, low = -(o[13]! + 1) / 2 / s.y, near = -((o[14]! + 1) / 2) * s.z;
    set(this.shop, new THREE.Box3(new THREE.Vector3(lo, low, whole.min.z), new THREE.Vector3(lo + 1 / s.x, low + 1 / s.y, near + s.z)), travel);
    this.camera.projectionMatrix.copy(toClip(whole, right, up, travel)); this.camera.projectionMatrixInverse.copy(this.camera.projectionMatrix).invert();
    this.toFar.multiplyMatrices(HALF, this.camera.projectionMatrix);
  }

  /** Draws the map that this picture reads and hands it to the shaders in `light`. */
  render(r: THREE.WebGLRenderer, outdoors: boolean, light: Uniforms, batches: readonly Batch[], holes: number): void {
    const from = outdoors ? this.fine : this.shop, caster = this.shop.casterUniforms.uShadowViewProj!;
    if (!this.drawn) {
      this.drawn = true; caster.value = this.camera.projectionMatrix;
      draw(r, this.scene, this.camera, this.rt, batches.filter((b) => b.placement.kind === 'static'), (b) => b.sun, true, 0, 0.02);
    }
    caster.value = from.viewProj;
    from.render(r, batches, holes);
    caster.value = this.shop.viewProj;
    light.uSunDepth!.value = from.map; light.uSunMatrix!.value = from.matrix; light.uSunScale!.value = from.scale;
  }
}

const HALF = new THREE.Matrix4().set(0.5, 0, 0, 0.5, 0, 0.5, 0, 0.5, 0, 0, 0.5, 0.5, 0, 0, 0, 1);

/** World to clip space of a box along right, up and the way the light travels. */
function toClip(b: THREE.Box3, right: THREE.Vector3, up: THREE.Vector3, travel: THREE.Vector3): THREE.Matrix4 {
  const s = b.getSize(new THREE.Vector3()), row = (v: THREE.Vector3, size: number, from: number) => [(2 * v.x) / size, (2 * v.y) / size, (2 * v.z) / size, (-2 * from) / size - 1] as const;
  return new THREE.Matrix4().set(...row(right, s.x, b.min.x), ...row(up, s.y, b.min.y), ...row(travel, s.z, b.min.z), 0, 0, 0, 1);
}

/** Fits a shadow map to a box along right, up and the way the light travels. */
function set(sun: SunShadow, b: THREE.Box3, travel: THREE.Vector3): void {
  const s = b.getSize(new THREE.Vector3()), { width, height } = sun.map.image as { width: number; height: number };
  sun.viewProj.copy(toClip(b, sun.right, sun.up, travel));
  sun.matrix.multiplyMatrices(HALF, sun.viewProj);
  sun.scale.set(1 / s.x, 1 / s.y, s.z, Math.max(s.x / width, s.y / height));
  sun.camera.projectionMatrix.copy(sun.viewProj); sun.camera.projectionMatrixInverse.copy(sun.viewProj).invert();
}

/** How far along `l` from `p` a house stands, taken as a block on its outline; its face goes to `face`. Infinity when it is not met. */
export function blocks(h: Pick<House, 'box' | 'ring'>, p: THREE.Vector3, l: THREE.Vector3, face: THREE.Vector3): number {
  let from = 0, to = l.y > 1e-6 ? (h.box.max.y - p.y) / l.y : Infinity;
  for (let i = 0; i < h.ring.length; i++) {
    const a = h.ring[i]!, b = h.ring[(i + 1) % h.ring.length]!, nx = b.y - a.y, nz = a.x - b.x;
    // The outline runs so that this points into the house.
    const d = nx * l.x + nz * l.z, e = nx * (p.x - a.x) + nz * (p.z - a.y);
    if (Math.abs(d) < 1e-9) { if (e < 0) return Infinity; continue; }
    if (d > 0) { if (-e / d > from) { from = -e / d; face.set(-nx, 0, -nz); } } else to = Math.min(to, -e / d);
  }
  if (h.ring.length < 3 || from >= to) return Infinity;
  face.normalize();
  return from;
}
