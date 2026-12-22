import * as THREE from 'three';
import type { CutGroup, Vec3 } from './frame';

const smooth = THREE.MathUtils.smoothstep;
/** From this near to a wall the lens looks past it, m. */
const PAST = 0.1;

/**
 * How far the outer walls and the ceiling have made way for a lens at `cam`, 0 to 1, in a room of this size. A wall is all gone before the lens gets to
 * it: one that is half down passes right before a lens beside it, and an inch then hides everything. From afar it goes over a few degrees of a turn.
 */
export function wallsGone(cam: Vec3, [W, H, D]: Vec3): Record<Exclude<CutGroup, 'partition' | 'column'>, number> {
  const gone = (out: number, along: number, half: number) => smooth(out, -PAST - 0.3 - 0.15 * Math.max(0, Math.hypot(out, along) - half), -PAST);
  const [x, y, z] = cam;
  return { west: gone(-x - W / 2, z, D / 2), east: gone(x - W / 2, z, D / 2), north: gone(-z - D / 2, x, W / 2), south: gone(z - D / 2, x, W / 2), ceiling: smooth(y, H - 0.5, H + 0.1) };
}

/** How far a thing that stands in the room is between the lens and any of these points, 0 to 1. A lens inside it counts too. */
export function between(cam: Vec3, points: readonly Vec3[], { min, max }: THREE.Box3): number {
  if (min.x > max.x) return 0;
  const x = (min.x + max.x) / 2, half = (max.x - min.x) / 2, wide = max.z - min.z > 4 * half;
  let most = 0;
  for (const p of points) {
    // The place on the line of sight that comes closest to its middle, or the lens when that is already past it.
    const dx = p[0] - cam[0], dz = p[2] - cam[2], flat = wide ? Math.abs(dx) : Math.hypot(dx, dz);
    const s = wide ? (x - cam[0]) / dx : ((x - cam[0]) * dx + ((min.z + max.z) / 2 - cam[2]) * dz) / (dx * dx + dz * dz);
    if (!(s < 1 && s * flat > -half - PAST)) continue;
    const t = Math.max(0, s), at = [cam[0] + dx * t, cam[1] + (p[1] - cam[1]) * t, cam[2] + dz * t] as const;
    const inside = Math.min(half + (wide ? PAST : 0) - Math.abs(at[0] - x), at[2] - min.z, max.z - at[2], max.y - at[1]);
    most = Math.max(most, smooth(inside, -0.45, -0.1) * smooth(flat * (1 - s) - (wide ? 0 : half), 0.05, 0.25));
  }
  return most;
}
