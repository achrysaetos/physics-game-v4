import * as THREE from 'three';
import type { House } from './area';
import { blocks } from './beam';
import type { RoomSpec } from './frame';
import { daylightRGB } from './gl';
import type { StreetProbe } from './reflections';

/** Light on a grid of points, as the bake writes it: irradiance in kilolux, nine coefficients a colour a point, x fastest. */
export interface LightGrid { cells: readonly [number, number, number]; origin: readonly [number, number, number]; step: number; grid: Float32Array }

type RGB = readonly [number, number, number];
const FACADE: RGB = [0.36, 0.31, 0.25], GROUND: RGB = [0.17, 0.165, 0.16];
/** Kilolux that a wall and the ground get from everything but the sun. */
const SHADE = [4.5, 6.5] as const;
const RAYS = 96;

/** Until the street's own light is baked: sky, the houses that hide it, and what they and the ground throw back of it and of the sun. */
export function skyGrid(houses: readonly Pick<House, 'box' | 'ring'>[], all: THREE.Box3, room: RoomSpec): LightGrid {
  const step = 1, sun = new THREE.Vector3(...room.sun.dir).normalize().negate(), sunC = daylightRGB(room.sun.kelvin).toArray(), skyC = daylightRGB(6200).toArray(), up = new THREE.Vector3(0, 1, 0);
  const origin = [Math.floor(all.min.x) + 0.5, 0.3, Math.floor(all.min.z) + 0.5] as const, cells = [Math.ceil(all.max.x - origin[0]), 6, Math.ceil(all.max.z - origin[2])] as const;
  const grid = new Float32Array(cells[0] * cells[1] * cells[2] * 27), p = new THREE.Vector3(), q = new THREE.Vector3(), n = new THREE.Vector3(), other = new THREE.Vector3(), sum = new Float64Array(12);
  const rays = Array.from({ length: RAYS }, (_, i) => { const y = 1 - (2 * i + 1) / RAYS, r = Math.sqrt(1 - y * y), a = i * 2.399963; return new THREE.Vector3(r * Math.cos(a), y, r * Math.sin(a)); });
  const skies = rays.map((d) => skyAt(d, sun));
  const back = (at: THREE.Vector3, face: THREE.Vector3, hue: RGB, shade: number, k: number): number => {
    const nl = face.dot(sun), lit = nl > 0 && !houses.some((h) => blocks(h, at, sun, other) < Infinity) ? (room.sun.lux / 1000) * nl : 0;
    return (hue[k]! * (lit * sunC[k]! + shade * skyC[k]!)) / Math.PI;
  };
  for (let z = 0; z < cells[2]; z++) for (let y = 0; y < cells[1]; y++) for (let x = 0; x < cells[0]; x++) {
    p.set(origin[0] + x * step, origin[1] + y * step, origin[2] + z * step);
    if (!clear(p, houses, step)) continue;
    sum.fill(0);
    rays.forEach((d, i) => {
      let near = d.y < 0 ? -p.y / d.y : Infinity, wall = false;
      for (const h of houses) { const t = blocks(h, p, d, other); if (t < near) { near = t; n.copy(other); wall = true; } }
      q.copy(p).addScaledVector(d, near - 0.02);
      for (let k = 0; k < 3; k++) {
        const L = near === Infinity ? skies[i]![k]! * 5.2 * skyC[k]! : wall ? back(q, n, FACADE, SHADE[0], k) : back(q, up, GROUND, SHADE[1], k);
        sum[k]! += L; sum[3 + k]! += L * d.x; sum[6 + k]! += L * d.y; sum[9 + k]! += L * d.z;
      }
    });
    // Mean light, then three times its mean times direction; the coefficients of irradiance from them.
    const at = ((z * cells[1] + y) * cells[0] + x) * 27;
    for (let k = 0; k < 3; k++) { grid[at + k] = (sum[k]! / RAYS) * Math.PI; for (let j = 1; j < 4; j++) grid[at + j * 3 + k] = ((3 * sum[j * 3 + k]!) / RAYS) * (Math.PI / 1.5); }
  }
  return { cells, origin, step, grid };
}

/** Eight places spread evenly over the open ground, each as far from its neighbours as from the edge of its share. */
export function streetProbes(houses: readonly Pick<House, 'box' | 'ring'>[], all: THREE.Box3): StreetProbe[] {
  const open: THREE.Vector3[] = [], face = new THREE.Vector3(), ways = [[1, 0], [0, 1], [-1, 0], [0, -1]].map(([x, z]) => new THREE.Vector3(x, 0, z));
  const gap = (p: THREE.Vector3, way: THREE.Vector3) => Math.min(...houses.map((h) => blocks(h, p, way, face)));
  for (let x = all.min.x + 0.5; x < all.max.x; x++) for (let z = all.min.z + 0.5; z < all.max.z; z++) { const p = new THREE.Vector3(x, 1.6, z); if (ways.every((w) => gap(p, w) > 0.9)) open.push(p); }
  let at = Array.from({ length: 8 }, (_, i) => open[Math.floor(((i + 0.5) * open.length) / 8)]!).filter(Boolean).map((p) => p.clone());
  const nearest = (p: THREE.Vector3, list: readonly THREE.Vector3[]) => list.reduce((b, q, i) => (q.distanceToSquared(p) < list[b]!.distanceToSquared(p) ? i : b), 0);
  for (let k = 0; k < 12; k++) {
    const share = open.map((p) => nearest(p, at));
    at = at.map((a, i) => { const own = open.filter((_, j) => share[j] === i); return own.length ? open[nearest(own.reduce((s, p) => s.add(p), new THREE.Vector3()).divideScalar(own.length), open)]!.clone() : a; });
  }
  // The street is taken for a long room without a ceiling, as wide as it is at most places near by.
  const middling = (p: THREE.Vector3, way: THREE.Vector3) => [-2, -1, 0, 1, 2].map((s) => Math.min(gap(p.clone().add(new THREE.Vector3(way.z * s, 0, way.x * s)), way), 60)).sort((a, b) => a - b)[2]!;
  return at.map((p) => { const [e, s, w, n] = ways.map((way) => middling(p, way)) as [number, number, number, number]; return { at: p, clear: new THREE.Vector4(p.x - w, p.z - n, p.x + e, p.z + s) }; });
}

/** In units of the light that `uSkyE` stands for. The same as `clearSky` in sky.glsl. */
function skyAt(d: THREE.Vector3, sun: THREE.Vector3): RGB {
  const off = Math.acos(THREE.MathUtils.clamp(d.dot(sun), -1, 1)), low = Math.exp(-3 * Math.max(d.y, 0)), near = Math.exp(-6 * off), wide = Math.exp(-3 * off);
  return [0.05 + 1.01 * low + 7.45 * near + 0.65 * wide, 0.16 + 1.3 * low + 7.14 * near + 0.99 * wide, 0.43 + 1.15 * low + 4.64 * near + 1.74 * wide];
}

/** Moves a point that lies just inside a house out before its wall, so that nothing near the wall reads the dark in it. False further in. */
function clear(p: THREE.Vector3, houses: readonly Pick<House, 'box' | 'ring'>[], reach: number): boolean {
  for (const h of houses) {
    if (p.y > h.box.max.y || h.ring.length < 3) continue;
    let near = Infinity, nx = 0, nz = 0;
    h.ring.forEach((a, i) => {
      const b = h.ring[(i + 1) % h.ring.length]!, l = a.distanceTo(b), x = (b.y - a.y) / l, z = (a.x - b.x) / l, d = x * (p.x - a.x) + z * (p.z - a.y);
      if (d < near) { near = d; nx = x; nz = z; }
    });
    if (near > reach) return false;
    if (near > -0.1) { p.x -= nx * (near + 0.1); p.z -= nz * (near + 0.1); }
  }
  return true;
}
