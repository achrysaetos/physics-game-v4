import type { Vec3 } from '../render/frame';

export type V3 = [number, number, number];
export const add = (a: Vec3, b: Vec3, k = 1): V3 => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
export const sub = (a: Vec3, b: Vec3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const dot = (a: Vec3, b: Vec3): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: Vec3, b: Vec3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
export const length = (a: Vec3): number => Math.hypot(a[0], a[1], a[2]);
export const unit = (a: Vec3): V3 => { const n = length(a) || 1; return [a[0] / n, a[1] / n, a[2] / n]; };
export const clamp = (x: number, low: number, high: number): number => Math.min(high, Math.max(low, x));
export const smooth = (x: number, from: number, to: number): number => { const t = clamp((x - from) / (to - from), 0, 1); return t * t * (3 - 2 * t); };

/** A pose as the renderer gets it: seven numbers from `o` on, place and turn. */
export function turn(p: ArrayLike<number>, o: number, v: Vec3, back = false): V3 {
  const s = back ? -1 : 1, x = p[o + 3]! * s, y = p[o + 4]! * s, z = p[o + 5]! * s, w = p[o + 6]!;
  const t = cross([x, y, z], v).map((c) => 2 * c) as V3, c = cross([x, y, z], t);
  return [v[0] + w * t[0] + c[0], v[1] + w * t[1] + c[1], v[2] + w * t[2] + c[2]];
}

/** The line of sight through one point of the picture. */
export interface Sight { from: Vec3; way: Vec3; /** Straight into the picture. */ ahead: Vec3 }

/** `x` and `y` are shares of the picture's width and height, from the top left. */
export function sight(view: { position: Vec3; target: Vec3; fovY: number }, x: number, y: number, aspect: number): Sight {
  const ahead = unit(sub(view.target, view.position)), right = unit([-ahead[2], 0, ahead[0]]), up = cross(right, ahead), h = Math.tan(view.fovY / 2);
  return { from: view.position, way: unit(add(add(ahead, right, (2 * x - 1) * h * aspect), up, (1 - 2 * y) * h)), ahead };
}

/** Where a point is in the picture, as shares of its width and height from the top left. */
export function seen(view: { position: Vec3; target: Vec3; fovY: number }, p: Vec3, aspect: number): [number, number] {
  const ahead = unit(sub(view.target, view.position)), right = unit([-ahead[2], 0, ahead[0]]), up = cross(right, ahead), d = sub(p, view.position), h = 2 * Math.tan(view.fovY / 2) * dot(d, ahead);
  return [0.5 + dot(d, right) / h / aspect, 0.5 - dot(d, up) / h];
}

/** Where a line of sight goes through a plane. Null when it runs along it or away from it. */
export function meet(s: Sight, on: Vec3, normal: Vec3): V3 | null {
  const across = dot(s.way, normal), t = dot(sub(on, s.from), normal) / across;
  return Math.abs(across) > 1e-3 && t > 0 ? add(s.from, s.way, t) : null;
}
