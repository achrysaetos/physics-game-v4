import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import type { Area, AreaCut } from '../world/area';
import { bake, loadGlb, meshes } from './art';
import { blockoutLook, propGeometry } from './blockout';
import type { WorldDefs } from './frame';
import { u } from './gl';
import { LookBook } from './looks';
import type { Batch, SurfaceFactory } from './surfaces';

/** Metres along an edge of the squares an area is drawn in. */
const CELL = 8;
/** How far behind its walls the block starts that fills a house: its rooms reach that deep. Walls the sun does not shine on have it close behind them in the sun's map, so that no light crosses a corner from window to window. */
const DEEP = 1.7, SHALLOW = 0.4;
/** Shops go further back, up to their ceiling. Their fronts face along x. */
const SHOP = 3.3, CEILING = 3.1;

/** Solids that are lowered together when they stand before the lens. */
export interface House {
  id: string;
  box: THREE.Box3;
  /** How high it stands when it is lowered. */
  down: number;
  /** The shop's wall it belongs to and goes with. */
  with: AreaCut['with'] | null;
  /** Keeps what lies below `w`. */
  plane: THREE.IUniform<THREE.Vector4>;
  batches: Batch[];
  /** What is left to see of it when it is lowered: its plan, filled in. */
  plan: Batch | null;
  /** The sides of that plan, while nothing else of the house is drawn: its own walls stand in the same place. */
  skirt: Batch | null;
  /** Its outline on the ground: x and z. */
  ring: THREE.Vector2[];
}
export interface LoadedArea { houses: House[]; /** Ground and whatever is never lowered. */ open: Batch[]; box: THREE.Box3 }

/** Linear colour of a look that has no picture yet, and how rough it is. */
const PLAIN: Record<string, readonly [number, number, number]> = {
  flags: [0.33, 0.32, 0.29], kerb: [0.36, 0.35, 0.33], asphalt: [0.075, 0.075, 0.078], earth: [0.12, 0.1, 0.08], setts: [0.17, 0.16, 0.155], yard_concrete: [0.3, 0.29, 0.27],
  stock_brick: [0.42, 0.33, 0.2], red_brick: [0.36, 0.15, 0.1], painted_brick: [0.62, 0.6, 0.55], dark_red_brick: [0.23, 0.085, 0.06], ext_brick: [0.32, 0.17, 0.12], stucco: [0.62, 0.58, 0.49], stone: [0.45, 0.42, 0.35],
  trim_white: [0.7, 0.69, 0.65], sash_white: [0.72, 0.71, 0.68], slates: [0.1, 0.105, 0.12], terracotta: [0.4, 0.17, 0.09], shutter: [0.36, 0.37, 0.37], shutter_box: [0.36, 0.37, 0.37], blind: [0.6, 0.56, 0.47], dim: [0.02, 0.018, 0.016], inner_wall: [0.4, 0.38, 0.34],
  paint_own: [0.05, 0.09, 0.08], paint_red: [0.3, 0.025, 0.02], paint_black: [0.02, 0.02, 0.022], paint_blue: [0.03, 0.07, 0.16], paint_cream: [0.62, 0.55, 0.39], paint_green: [0.03, 0.1, 0.05], skip_paint: [0.55, 0.33, 0.03], column_paint: [0.06, 0.09, 0.08],
  stall_tiles: [0.5, 0.5, 0.47], stall_green: [0.05, 0.13, 0.08], stall_oxblood: [0.16, 0.03, 0.025], lead: [0.2, 0.205, 0.215], cast_iron: [0.03, 0.03, 0.032], galvanised: [0.42, 0.43, 0.44], aluminium: [0.5, 0.5, 0.51], bollard: [0.03, 0.03, 0.032], shelter: [0.05, 0.055, 0.06], gate_boards: [0.22, 0.15, 0.09], gate_paint: [0.05, 0.09, 0.08], floorboards: [0.24, 0.15, 0.08],
};
const plain = (look: string, mat: string) => PLAIN[look] ?? PLAIN[look.replace(/_sign$/, '')] ?? blockoutLook(mat).color!;

/** What an area's package holds, as draws: one a house and square, whatever it is made of. `lightMap` is its baked light, on `uv1`. */
export async function loadArea(area: Area, world: WorldDefs, factory: SurfaceFactory, r: THREE.WebGLRenderer, lightMap: THREE.Texture | null): Promise<LoadedArea> {
  const mat = world.materials.findIndex((m) => m.id === 'concrete'), box = new THREE.Box3();
  const houses = area.cuts.map((c): House => ({
    id: c.id, box: new THREE.Box3(new THREE.Vector3(...c.lo), new THREE.Vector3(...c.hi)), down: c.down, with: c.with ?? null, plane: u(new THREE.Vector4(0, 1, 0, 1e3)), batches: [], plan: null, skirt: null, ring: [],
  }));
  const roofs = new Map<House, number>(), travel = world.room.sun.dir, open: Batch[] = [], feet = new Map<House, THREE.Vector3[]>(), book = new LookBook();
  const [still, fixed] = await Promise.all(['static', 'fixed'].map((n) => loadGlb(`${area.base}${n}.glb`)));
  /** Everything of one house in one square, by what the shader has to read for it. */
  const squares = new Map<string, { house: House | null; art: boolean; cut: boolean; parts: THREE.BufferGeometry[] }>();
  const put = (g: THREE.BufferGeometry, house: House | null, cell: string, art: boolean, cut = false) => {
    const key = `${house?.id ?? ''}|${cell}|${art}|${cut}|${g.hasAttribute('uv1')}`, q = squares.get(key) ?? { house, art, cut, parts: [] };
    squares.set(key, q); q.parts.push(g);
  };
  const houseOf = (id: unknown) => houses.find((h) => h.id === id) ?? null;
  for (const s of area.solids) {
    const g = propGeometry([{ ...(s.shape === 'box' && s.size ? { box: [s.size[0] / 2, s.size[1] / 2, s.size[2] / 2] } : { hull: s.points ?? [] }), ...(s.pos ? { pos: s.pos } : {}), ...(s.quat ? { quat: s.quat } : {}) }]);
    g.computeBoundingBox();
    const b = g.boundingBox!, c = b.getCenter(new THREE.Vector3()), p = g.getAttribute('position'), rgb = plain(s.look ?? '', s.mat), house = houseOf(s.cut);
    box.union(b);
    if (house && b.min.y < 0.5) { const l = feet.get(house) ?? []; feet.set(house, l); for (let i = 0; i < p.count; i++) l.push(new THREE.Vector3().fromBufferAttribute(p, i)); }
    if (house && Math.max(b.max.x - b.min.x, b.max.z - b.min.z) > 0.4 * Math.max(house.box.max.x - house.box.min.x, house.box.max.z - house.box.min.z)) roofs.set(house, Math.max(roofs.get(house) ?? 0, b.max.y));
    // A solid is only drawn while its art is missing.
    if (s.look?.startsWith('t_') ? fixed : still) continue;
    const color = new Float32Array(p.count * 4);
    for (let i = 0; i < p.count; i++) color.set([...rgb, 1], i * 4);
    g.setAttribute('color', new THREE.BufferAttribute(color, 4));
    put(g, house, `${Math.floor(c.x / CELL)}|${Math.floor(c.z / CELL)}`, false);
  }
  for (const root of [still, fixed]) for (const m of root ? meshes(root) : []) {
    const [cut, , cell] = (m.name || m.parent?.name || '').split('__'), material = Array.isArray(m.material) ? m.material[0]! : m.material;
    put(worn(bake(m, root!), book.add(material)), houseOf(cut), cell ?? '', true, material.transparent || material.alphaTest > 0);
  }
  await book.upload(r, factory.press);
  for (const { house, art, cut, parts } of squares.values()) {
    const batch = factory.batch(mergeGeometries(parts)!, { mat, rough: 0.85, ...(lightMap && parts[0]!.hasAttribute('uv1') ? { lightMap, lightMapScale: 1000 } : {}), ...(art ? { looks: { uniforms: book.uniforms, defines: LookBook.defines } } : {}), ...(house ? { cutPlane: house.plane } : {}), ...(cut ? { alpha: true } : {}) }, { kind: 'static' }, cut ? { sun: false, cube: false } : {});
    (house?.batches ?? open).push(batch);
  }
  for (const h of houses) { const p = feet.get(h); if (p && !h.with) { h.ring = outline(p); planOf(h, factory, mat); 
    const roof = roofs.get(h) ?? 0, seen = coreOf(h, roof, (_x, _z, deep) => deep), sun = coreOf(h, roof, (x, z, deep) => (x * travel[0] + z * travel[2] > 0.3 ? deep : SHALLOW));
    if (seen) h.batches.push(factory.batch(mergeGeometries([roofed(seen), ...shared(h, roof, houses)])!, { mat, rough: 0.95, cutPlane: h.plane }, { kind: 'static' }, { sun: false }));
    if (sun) h.batches.push(factory.batch(sun, { mat }, { kind: 'static' }, { seen: false, cube: false }));
  } }
  return { houses, open, box };
}

/** What a house is full of behind its rooms: the art is a shell, and neither the sun nor the sky may show through it. Null for walls and gates. */
function coreOf(h: House, roof: number, behind: (x: number, z: number, deep: number) => number): THREE.BufferGeometry | null {
  const { min, max } = h.box, n = h.ring.length;
  if (n < 3 || roof < 1) return null;
  const parts = ([[SHOP, 0, Math.min(CEILING, roof - 0.05)], [DEEP, CEILING, roof - 0.05]] as const).flatMap(([deep, foot, top]) => {
    let ring = [new THREE.Vector2(min.x, min.z), new THREE.Vector2(max.x, min.z), new THREE.Vector2(max.x, max.z), new THREE.Vector2(min.x, max.z)];
    // Cut a slab as large as the house back to behind each of its walls; x and z point into it.
    h.ring.forEach((a, i) => {
      const b = h.ring[(i + 1) % n]!, l = a.distanceTo(b), x = (b.y - a.y) / l, z = (a.x - b.x) / l, inside = (v: THREE.Vector2) => x * (v.x - a.x) + z * (v.y - a.y) - behind(x, z, Math.abs(x) > 0.99 ? deep : DEEP);
      ring = ring.flatMap((v, k) => { const w = ring[(k + 1) % ring.length]!, d = inside(v), e = inside(w); return [...(d >= 0 ? [v] : []), ...(d * e < 0 ? [v.clone().lerp(w, d / (d - e))] : [])]; });
    });
    return top <= foot || ring.length < 3 ? [] : [{ hull: ring.flatMap((v) => [[v.x, foot, v.y], [v.x, top, v.y]] as [number, number, number][]) }];
  });
  return parts.length ? propGeometry(parts) : null;
}

/** Plain brick along the sides that a house shares with the next one, which only show when that one is lowered. */
function shared(h: House, roof: number, all: readonly House[]): THREE.BufferGeometry[] {
  return h.ring.flatMap((a, i) => {
    const b = h.ring[(i + 1) % h.ring.length]!, l = a.distanceTo(b), x = (b.y - a.y) / l, z = (a.x - b.x) / l, out = new THREE.Vector3((a.x + b.x) / 2 - x * 0.2, 2, (a.y + b.y) / 2 - z * 0.2);
    if (l < 2 || !all.some((o) => o !== h && o.box.containsPoint(out))) return [];
    const at = (p: THREE.Vector2, k: number) => [0, roof].map((y) => [p.x + x * k, y, p.y + z * k] as [number, number, number]);
    const g = propGeometry([{ hull: [0.03, 0.06].flatMap((k) => [...at(a, k), ...at(b, k)]) }]), n = g.getAttribute('position').count;
    g.setAttribute('color', new THREE.BufferAttribute(new Float32Array(n * 4).map((_, k) => [0.3, 0.215, 0.15, 1][k & 3]!), 4));
    return [g];
  });
}

/** Dark walls and a lead roof for what fills a house. */
function roofed(g: THREE.BufferGeometry): THREE.BufferGeometry {
  const n = g.getAttribute('normal'), color = new Float32Array(n.count * 4);
  for (let i = 0; i < n.count; i++) color.set(n.getY(i) > 0.7 ? [0.2, 0.205, 0.215, 1] : [0.02, 0.018, 0.016, 1], i * 4);
  g.setAttribute('color', new THREE.BufferAttribute(color, 4));
  return g;
}

/** A mesh that says in the last channel of its colour which look it wears. */
function worn(g: THREE.BufferGeometry, look: number): THREE.BufferGeometry {
  const n = g.getAttribute('position').count, had = g.getAttribute('color'), color = new Uint8Array(n * 4), out = new THREE.BufferGeometry();
  for (let i = 0; i < n; i++) color.set(had ? [had.getX(i) * 255, had.getY(i) * 255, had.getZ(i) * 255, look] : [255, 255, 255, look], i * 4);
  for (const k of ['position', 'normal', 'uv', 'uv1']) { const a = g.getAttribute(k); if (a) out.setAttribute(k, a); }
  if (!out.hasAttribute('uv')) out.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(n * 2), 2));
  out.setAttribute('color', new THREE.BufferAttribute(color, 4, true)); out.setIndex(g.index ?? [...Array(n).keys()]);
  return out;
}

/** Fills in the outline of a house at the height it is lowered to, with a skirt round it. */
export function planOf(house: House, factory: SurfaceFactory, mat: number): void {
  const { ring } = house;
  const part = (corners: readonly (readonly [THREE.Vector2, number])[], normals: readonly (readonly [number, number, number])[]): Batch => {
    const g = new THREE.BufferGeometry();
    // `y` of an upright corner: 0 for its foot, 1 for the height of the cut.
    g.setAttribute('position', new THREE.Float32BufferAttribute(corners.flatMap(([v, y]) => [v.x, y, v.y]), 3)); g.setAttribute('normal', new THREE.Float32BufferAttribute(normals.flat(), 3));
    g.setAttribute('aSpan', new THREE.Float32BufferAttribute(corners.flatMap(() => [house.box.min.y, house.box.max.y]), 2));
    const batch = factory.batch(g, { mat, color: [0.2, 0.185, 0.165], rough: 0.95, cutPlane: house.plane }, { kind: 'static' }, { sun: false, cube: false });
    batch.mesh.frustumCulled = false;
    return batch;
  };
  const lid = ring.slice(1, -1).flatMap((_, i) => [0, i + 1, i + 2].map((k) => [ring[k]!, 0] as const));
  const sides = ring.map((a, i) => [a, ring[(i + 1) % ring.length]!] as const);
  house.plan = part(lid, lid.map(() => [0, 1, 0]));
  house.skirt = part(sides.flatMap(([a, b]) => [[a, 0], [b, 0], [b, 1], [a, 0], [b, 1], [a, 1]] as const), sides.flatMap(([a, b]) => { const l = a.distanceTo(b); return Array(6).fill([-(b.y - a.y) / l, 0, (b.x - a.x) / l]); }));
}

/** The smallest convex outline round points seen from above: x and z, so ordered that each triangle of its fan faces up. */
export function outline(points: readonly THREE.Vector3[]): THREE.Vector2[] {
  const p = points.map((v) => new THREE.Vector2(v.x, v.z)).sort((a, b) => a.x - b.x || a.y - b.y);
  const side = (list: THREE.Vector2[]) => {
    const out: THREE.Vector2[] = [];
    for (const v of list) {
      while (out.length > 1) { const a = out.at(-2)!, b = out.at(-1)!; if ((b.x - a.x) * (v.y - a.y) - (b.y - a.y) * (v.x - a.x) > 1e-6) break; out.pop(); }
      out.push(v);
    }
    return out.slice(0, -1);
  };
  return [...side(p), ...side([...p].reverse())].reverse();
}
