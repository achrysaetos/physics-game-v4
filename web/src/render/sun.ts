import * as THREE from 'three';
import { depthTexture, target, u, type Uniforms } from './gl';
import type { RoomSpec } from './frame';
import type { Batch } from './surfaces';

export const SUN_MAP = 4096;

/** The sun's depth map, fitted to the light that comes through the shop front's panes. */
export class SunShadow {
  readonly dir = new THREE.Vector3();   // toward the sun
  readonly map = depthTexture(SUN_MAP, SUN_MAP);
  private readonly rt = target(SUN_MAP, SUN_MAP, [{ type: THREE.UnsignedByteType, format: THREE.RedFormat }], this.map);
  private readonly stillRt = target(SUN_MAP, SUN_MAP, [{ type: THREE.UnsignedByteType, format: THREE.RedFormat }], depthTexture(SUN_MAP, SUN_MAP));
  private kept: Batch[] = [];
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
    this.scale.set(1 / w, 1 / h, depth, Math.max(w, h) / SUN_MAP);
    this.camera.projectionMatrix.copy(this.viewProj);
    this.camera.projectionMatrixInverse.copy(this.viewProj).invert();
  }

  /** The fixed room is drawn once and kept until a hole is made in it; only what moves is drawn again. */
  render(r: THREE.WebGLRenderer, batches: readonly Batch[], holes: number): void {
    const still = batches.filter((b) => b.placement.kind === 'static'), sun = (b: Batch) => b.sun;
    if (holes !== this.holes || still.length !== this.kept.length || still.some((b, i) => b !== this.kept[i])) {
      draw(r, this.scene, this.camera, this.stillRt, still, sun, true);
      this.kept = still; this.holes = holes;
    }
    const gl = r.getContext() as WebGL2RenderingContext, frame = (rt: THREE.WebGLRenderTarget) => (r.properties.get(rt) as { __webglFramebuffer: WebGLFramebuffer }).__webglFramebuffer;
    r.setRenderTarget(this.rt);
    r.state.bindFramebuffer(gl.READ_FRAMEBUFFER, frame(this.stillRt)); r.state.bindFramebuffer(gl.DRAW_FRAMEBUFFER, frame(this.rt));
    gl.blitFramebuffer(0, 0, SUN_MAP, SUN_MAP, 0, 0, SUN_MAP, SUN_MAP, gl.DEPTH_BUFFER_BIT, gl.NEAREST);
    draw(r, this.scene, this.camera, this.rt, batches.filter((b) => b.placement.kind !== 'static'), sun, false);
  }
}

const FRUSTUM = new THREE.Frustum(), CLIP = new THREE.Matrix4();

/** Draws every batch in the camera's sight with the material that `pick` returns. */
export function draw(
  r: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera, rt: THREE.WebGLRenderTarget | null,
  batches: readonly Batch[], pick: (b: Batch) => THREE.Material | null, clear: boolean, face = 0,
): void {
  scene.children.length = 0;
  FRUSTUM.setFromProjectionMatrix(CLIP.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse));
  for (const b of batches) {
    if (b.hidden || (b.bounds && !FRUSTUM.intersectsSphere(b.bounds))) continue;
    const m = pick(b);
    if (!m) continue;
    b.mesh.material = m;
    scene.children.push(b.mesh);
  }
  r.setRenderTarget(rt, face);
  if (clear) r.clear(true, true, false);
  r.render(scene, camera);
}
