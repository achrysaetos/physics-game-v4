import * as THREE from 'three';
import { depthTexture, glsl, Pass, target, u, type Uniforms } from './gl';
import laidFs from './glsl/laid.frag.glsl?raw';
import type { RoomSpec } from './frame';
import { levelsOf, pickLevel } from './lod';
import { Kind, type Batch } from './surfaces';

/** The windows are three times as wide as high, seen from the sun. */
const WIDE = 4096, HIGH = 2048, LESS = 0.75;
/** Frames a thing lies still before its shadow is kept, and how often newly settled things may join. */
const SETTLED = 30;

/** The sun's depth map, fitted to the light that comes through the shop front's panes. */
export class SunShadow {
  readonly dir = new THREE.Vector3();   // toward the sun
  readonly map = depthTexture(WIDE, HIGH, THREE.UnsignedShortType);
  private readonly rt = target(WIDE, HIGH, [{ type: THREE.UnsignedByteType, format: THREE.RedFormat }], this.map);
  private readonly stillRt = target(WIDE, HIGH, [{ type: THREE.UnsignedByteType, format: THREE.RedFormat }], depthTexture(WIDE, HIGH, THREE.UnsignedShortType));
  private readonly laid = new Pass('sun-still', glsl(laidFs), { uStill: u(this.stillRt.depthTexture) }, { depthTest: true, depthWrite: true, depthFunc: THREE.AlwaysDepth });
  private kept = new Set<Batch>();
  private age = 0;
  private holes = -1;
  readonly camera = new THREE.OrthographicCamera();
  private readonly scene = new THREE.Scene();
  readonly viewProj = new THREE.Matrix4();
  readonly casterUniforms: Uniforms = { uShadowViewProj: u(this.viewProj) };
  readonly matrix = new THREE.Matrix4();
  readonly scale = new THREE.Vector4();
  readonly right = new THREE.Vector3();
  readonly up = new THREE.Vector3();

  constructor() { this.scene.matrixWorldAutoUpdate = false; }

  /** A smaller map for machines that struggle. */
  shrink(): void {
    for (const rt of [this.rt, this.stillRt]) rt.setSize(WIDE * LESS, HIGH * LESS);
    this.holes = -1; this.texel();
  }
  private texel(): void { this.scale.w = Math.max(1 / (this.scale.x * this.rt.width), 1 / (this.scale.y * this.rt.height)); }

  fit(room: RoomSpec): void {
    const travel = new THREE.Vector3(...room.sun.dir).normalize();
    this.holes = -1;
    this.dir.copy(travel).negate();
    const right = this.right.set(0, 1, 0).cross(this.dir).normalize(), up = this.up.copy(this.dir).cross(right);
    const lo = new THREE.Vector2(Infinity, Infinity), hi = new THREE.Vector2(-Infinity, -Infinity);
    const grow = (p: THREE.Vector3) => { const v = new THREE.Vector2(p.dot(right), p.dot(up)); lo.min(v); hi.max(v); };
    const fronts = room.panes.filter((p) => p.pos[0] < -room.size[0] / 2);
    for (const p of fronts) {
      const q = new THREE.Quaternion(...p.quat);
      for (const x of [-0.5, 0.5]) for (const y of [-0.5, 0.5])
        grow(new THREE.Vector3(x * p.size[0], y * p.size[1], 0).applyQuaternion(q).add(new THREE.Vector3(...p.pos)));
    }
    if (!fronts.length) for (const y of [0, room.size[1]]) for (const z of [-0.5, 0.5]) grow(new THREE.Vector3(-room.size[0] / 2, y, z * room.size[2]));
    lo.addScalar(-0.06); hi.addScalar(0.06);
    let near = Infinity, far = -Infinity;
    for (const x of [-0.56, 0.54]) for (const y of [-0.05, 1.1]) for (const z of [-0.55, 0.55]) {
      const d = new THREE.Vector3(x * room.size[0], y * room.size[1], z * room.size[2]).dot(travel);
      near = Math.min(near, d); far = Math.max(far, d);
    }
    const w = hi.x - lo.x, h = hi.y - lo.y, depth = far - near;
    // Rows: right, up, travel; straight to clip space.
    this.viewProj.set(
      (2 * right.x) / w, (2 * right.y) / w, (2 * right.z) / w, (-2 * lo.x) / w - 1,
      (2 * up.x) / h, (2 * up.y) / h, (2 * up.z) / h, (-2 * lo.y) / h - 1,
      (2 * travel.x) / depth, (2 * travel.y) / depth, (2 * travel.z) / depth, (-2 * near) / depth - 1,
      0, 0, 0, 1);
    this.matrix.set(0.5, 0, 0, 0.5, 0, 0.5, 0, 0.5, 0, 0, 0.5, 0.5, 0, 0, 0, 1).multiply(this.viewProj);
    this.scale.set(1 / w, 1 / h, depth, 0); this.texel();
    this.camera.projectionMatrix.copy(this.viewProj);
    this.camera.projectionMatrixInverse.copy(this.viewProj).invert();
  }

  holds(b: Batch): boolean { return this.kept.has(b); }

  /** The room and whatever lies still in it are drawn once and kept; only what moves is drawn every frame. */
  render(r: THREE.WebGLRenderer, batches: readonly Batch[], holes: number): void {
    const sun = (b: Batch) => b.sun, still = batches.filter((b) => b.sun && (b.placement.kind === 'static' || (b.placement.kind === 'instanced' && b.placement.object === Kind.Prop && b.rest > SETTLED)));
    const grown = still.some((b) => !this.kept.has(b)), stale = still.filter((b) => this.kept.has(b)).length < this.kept.size;
    if (holes !== this.holes || stale || (grown && this.age > SETTLED)) {
      draw(r, this.scene, this.camera, this.stillRt, still, sun, true, 0, 0.0006);
      this.kept = new Set(still); this.holes = holes; this.age = 0;
    }
    this.age++;
    // All in one go over the same target, because chips that draw in tiles read and write the whole map each time it is taken up again.
    this.laid.run(r, this.rt);
    draw(r, this.scene, this.camera, this.rt, batches.filter((b) => !this.kept.has(b)), sun, false);
    const gl = r.getContext() as WebGL2RenderingContext;
    gl.invalidateFramebuffer(gl.FRAMEBUFFER, [gl.COLOR_ATTACHMENT0]);
  }
}

const FRUSTUM = new THREE.Frustum(), CLIP = new THREE.Matrix4();

/** Draws every batch in the camera's sight with the material that `pick` returns, as finely as the view needs or to within `reach` metres. */
export function draw(
  r: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera, rt: THREE.WebGLRenderTarget | null,
  batches: readonly Batch[], pick: (b: Batch) => THREE.Material | null, clear: boolean, face = 0, reach?: number,
): void {
  scene.children.length = 0;
  FRUSTUM.setFromProjectionMatrix(CLIP.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
  for (const b of batches) {
    if (b.hidden || (b.bounds && !FRUSTUM.intersectsSphere(b.bounds))) continue;
    const m = pick(b);
    if (!m) continue;
    b.mesh.material = m;
    b.drawn = b.level && reach !== undefined ? pickLevel(levelsOf(b.mesh.geometry)!, reach) : b.level;
    scene.children.push(b.mesh);
  }
  r.setRenderTarget(rt, face);
  if (clear) r.clear(true, true, false);
  r.render(scene, camera);
}
