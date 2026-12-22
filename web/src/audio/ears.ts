import type { CameraState, Vec3 } from '../render/frame';
import type { AreaAir } from '../world/area';
import { beyond, shopAir } from './areas';

/**
 * Where the ears are for a camera: on the line from the focus back to the camera, as far off as
 * the picture is tall there. Zooming in brings them closer although the camera stays put.
 * With places open outside (`air`) the ears stay in the air that holds `by`, or else the focus, and glide over as it passes from one to the next.
 */
export function earPosition(camera: CameraState, size: Vec3 | null, air: readonly AreaAir[] = [], by?: Vec3): [number, number, number] {
  const back = [0, 1, 2].map((k) => camera.position[k]! - camera.target[k]!);
  const reach = Math.hypot(...back) || 1;
  const depth = camera.focus ?? reach;
  const seen = 2 * depth * Math.tan(camera.fovY / 2);
  const off = Math.min(depth, Math.max(0.35, 0.9 * seen));
  const ear = [0, 1, 2].map((k) => camera.position[k]! + (back[k]! / reach) * (off - depth)) as [number, number, number];
  if (!size) return ear;
  if (air.length) return among([shopAir(size), ...air], ear, by ?? ([0, 1, 2].map((k) => camera.position[k]! - (back[k]! / reach) * depth) as [number, number, number]));
  const pad = 0.25;
  const hold = (v: number, lo: number, hi: number) => Math.min(hi - pad, Math.max(lo + pad, v));
  return [hold(ear[0], -size[0] / 2, size[0] / 2), hold(ear[1], 0, size[1]), hold(ear[2], -size[2] / 2, size[2] / 2)];
}

/**
 * Holds the ears off the closed sides of the box that `by` is in. In a doorway two boxes share them, so nothing jumps.
 * Where `by` leaves every box through a gap in a side, as into the side street, the ears go with it.
 */
function among(boxes: readonly AreaAir[], ear: Vec3, by: Vec3): [number, number, number] {
  const off = boxes.map((b) => beyond(b, by)), least = Math.min(...off), pad = 0.25;
  const share = off.map((d) => { const u = Math.min(1, Math.max(0, (0.6 - d) / 1.2)); return u * u * (3 - 2 * u); });
  if (!share.some((s) => s > 0)) share[off.indexOf(least)] = 1;
  const sum = share.reduce((a, b) => a + b), gone = 5 * Math.max(0, least - 0.2);
  return [0, 1, 2].map((k) => boxes.reduce((p, { lo, hi, faces }, i) => {
    const down = faces[2 * k] === null ? -Infinity : lo[k]! + pad - (by[k]! < lo[k]! ? gone : 0), up = faces[2 * k + 1] === null ? Infinity : hi[k]! - pad + (by[k]! > hi[k]! ? gone : 0);
    return p + (share[i]! / sum) * Math.min(up, Math.max(down, ear[k]!));
  }, 0)) as [number, number, number];
}
