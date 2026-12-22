import type { CameraState, Vec3 } from '../render/frame';

/**
 * Where the ears are for a camera: on the line from the focus back to the camera, as far off as
 * the picture is tall there. Zooming in brings them closer although the camera stays put.
 */
export function earPosition(camera: CameraState, size: Vec3 | null): [number, number, number] {
  const back = [0, 1, 2].map((k) => camera.position[k]! - camera.target[k]!);
  const reach = Math.hypot(...back) || 1;
  const depth = camera.focus ?? reach;
  const seen = 2 * depth * Math.tan(camera.fovY / 2);
  const off = Math.min(depth, Math.max(0.35, 0.9 * seen));
  const ear = [0, 1, 2].map((k) => camera.position[k]! + (back[k]! / reach) * (off - depth)) as [number, number, number];
  if (!size) return ear;
  const pad = 0.25;
  const hold = (v: number, lo: number, hi: number) => Math.min(hi - pad, Math.max(lo + pad, v));
  return [hold(ear[0], -size[0] / 2, size[0] / 2), hold(ear[1], 0, size[1]), hold(ear[2], -size[2] / 2, size[2] / 2)];
}
