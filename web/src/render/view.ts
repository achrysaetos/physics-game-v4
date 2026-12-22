import * as THREE from 'three';
import { u, type Uniforms } from './gl';
import type { CameraState, RoomSpec } from './frame';
import { FINEST } from './quality';

const halton = (i: number, b: number): number => { let f = 1, r = 0; while (i > 0) { f /= b; r += f * (i % b); i = Math.floor(i / b); } return r; };

/** Camera matrices for this frame and the last, and the uniforms made from them. */
export class View {
  readonly camera = new THREE.PerspectiveCamera();
  readonly viewProj = new THREE.Matrix4();        // jittered
  readonly viewProjNJ = new THREE.Matrix4();
  readonly prevViewProjNJ = new THREE.Matrix4();
  near = 1;
  far = 100;
  fovY = 0.3;
  focus = 10;
  fStop = 0;
  /** The camera has not moved since the last frame. */
  still = false;
  private key = '';
  private fresh = true;
  readonly uniforms: Uniforms = {
    uViewProj: u(this.viewProj), uInvViewProj: u(new THREE.Matrix4()), uViewProjNJ: u(this.viewProjNJ),
    uPrevViewProjNJ: u(this.prevViewProjNJ), uView: u(new THREE.Matrix4()), uRes: u(new THREE.Vector4()),
    uProjInfo: u(new THREE.Vector4()), uCam: u(new THREE.Vector3()), uCamFwd: u(new THREE.Vector3()),
    uJitter: u(new THREE.Vector2()), uTime: u(0), uExposure: u(1), uFrame: u(0), uEffort: u(new THREE.Vector4(...FINEST.effort)), uRoom: u(new THREE.Vector3()), uStands: u(new THREE.Vector4(100, 100, 100, 100)), uStandsIn: u(new THREE.Vector4(100, 0, 0, 100)), uPillar: u(new THREE.Vector4(100, 100, 0, 100)),
  };

  reset(): void { this.fresh = true; }

  /** Points the uniforms at another camera; `update` puts them back. */
  borrow(cam: THREE.PerspectiveCamera, size: number): void {
    const U = this.uniforms, vp = new THREE.Matrix4().multiplyMatrices(cam.projectionMatrix, cam.matrixWorldInverse), t = Math.tan(THREE.MathUtils.degToRad(cam.fov) / 2);
    for (const k of ['uViewProj', 'uViewProjNJ', 'uPrevViewProjNJ']) (U[k]!.value as THREE.Matrix4).copy(vp);
    (U.uInvViewProj!.value as THREE.Matrix4).copy(vp).invert();
    (U.uView!.value as THREE.Matrix4).copy(cam.matrixWorldInverse);
    (U.uRes!.value as THREE.Vector4).set(size, size, 1 / size, 1 / size);
    (U.uProjInfo!.value as THREE.Vector4).set(t * cam.aspect, t, cam.near, cam.far);
    (U.uCam!.value as THREE.Vector3).copy(cam.position);
    cam.getWorldDirection(U.uCamFwd!.value as THREE.Vector3);
    (U.uJitter!.value as THREE.Vector2).set(0, 0);
    this.fresh = true;
  }

  /** `beyond` is a box round everything outside the shop, where there is any. */
  update(c: CameraState, room: RoomSpec, w: number, h: number, frame: number, beyond: THREE.Box3 | null = null): void {
    const cam = this.camera, U = this.uniforms;
    const key = JSON.stringify([c, w, h]);
    this.still = key === this.key && !this.fresh;
    this.key = key;
    this.prevViewProjNJ.copy(this.viewProjNJ);
    cam.position.set(...c.position);
    cam.up.set(0, 1, 0);
    cam.lookAt(...c.target);
    cam.updateMatrixWorld(true);
    const fwd = new THREE.Vector3(...c.target).sub(cam.position);
    const reach = fwd.length();
    fwd.normalize();
    let near = Infinity, far = 0;
    for (const x of [-0.6, 0.6]) for (const y of [-0.1, 1.15]) for (const z of [-0.6, 0.6]) {
      const d = new THREE.Vector3(x * room.size[0], y * room.size[1], z * room.size[2]).sub(cam.position).dot(fwd);
      near = Math.min(near, d); far = Math.max(far, d);
    }
    // The footway outside the windows, up to its kerb.
    for (const z of [-0.6, 0.6]) far = Math.max(far, new THREE.Vector3(-0.78 * room.size[0], -0.2, z * room.size[2]).sub(cam.position).dot(fwd));
    if (beyond) {
      for (let k = 0; k < 8; k++) far = Math.max(far, new THREE.Vector3(k & 1 ? beyond.min.x : beyond.max.x, k & 2 ? beyond.min.y : beyond.max.y, k & 4 ? beyond.min.z : beyond.max.z).sub(cam.position).dot(fwd));
      // Nothing nearer than this is ever in the picture, and depth keeps its grain fine enough for the far end of the street.
      near = 0.25 * reach + 0.5;
    }
    this.near = Math.max(near - 0.5, 0.06); this.far = Math.max(far + 0.5, this.near + 1);
    this.fovY = c.fovY; this.focus = c.focus ?? reach; this.fStop = c.fStop ?? 0;
    const t = Math.tan(c.fovY / 2), aspect = w / h, n = this.near, f = this.far;
    const P = cam.projectionMatrix;
    P.set(1 / (t * aspect), 0, 0, 0, 0, 1 / t, 0, 0, 0, 0, -(f + n) / (f - n), (-2 * f * n) / (f - n), 0, 0, -1, 0);
    this.viewProjNJ.multiplyMatrices(P, cam.matrixWorldInverse);
    if (this.fresh) { this.prevViewProjNJ.copy(this.viewProjNJ); this.fresh = false; }
    const i = (frame % 256) + 1, jx = ((halton(i, 2) - 0.5) * 2) / w, jy = ((halton(i, 3) - 0.5) * 2) / h;
    P.elements[8] = -jx; P.elements[9] = -jy;
    cam.projectionMatrixInverse.copy(P).invert();
    this.viewProj.multiplyMatrices(P, cam.matrixWorldInverse);
    (U.uInvViewProj!.value as THREE.Matrix4).copy(this.viewProj).invert();
    (U.uView!.value as THREE.Matrix4).copy(cam.matrixWorldInverse);
    (U.uRes!.value as THREE.Vector4).set(w, h, 1 / w, 1 / h);
    (U.uProjInfo!.value as THREE.Vector4).set(t * aspect, t, n, f);
    (U.uCam!.value as THREE.Vector3).copy(cam.position);
    (U.uCamFwd!.value as THREE.Vector3).copy(fwd);
    (U.uJitter!.value as THREE.Vector2).set(jx, jy);
    U.uFrame!.value = frame;
    (U.uRoom!.value as THREE.Vector3).set(...room.size);
  }
}
