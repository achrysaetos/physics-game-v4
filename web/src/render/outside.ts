import * as THREE from 'three';
import type { Area } from '../world/area';
import { loadArea, outline, planOf, type House, type LoadedArea } from './area';
import { loadBake } from './art';
import { StreetSun } from './beam';
import { loadFar, type Far } from './backdrop';
import type { CameraState, RoomSpec, Vec3, WorldDefs } from './frame';
import { u, type Uniforms } from './gl';
import { MarkTable, STREET_CELLS } from './marks';
import { StreetPanes } from './panes';
import type { StreetProbe } from './reflections';
import { skyGrid, streetProbes, type LightGrid } from './skylight';
import type { SunShadow } from './sun';
import type { Batch, SurfaceFactory } from './surfaces';

/** Exposure outdoors, for the open shade of the houses; the shop's own is 9.9. */
const EV = 12.2;
/** Height at which a house that stands whole is cut: above every chimney. */
const WHOLE = 1e3;
/** Metres over which a house comes down as the view meets it. */
const SOFT = 0.5;
const HOUSES = 10;

/** Everything about the places round the shop that the picture needs. There is only one when a place is open. */
export class Outside {
  readonly uniforms: Uniforms = {
    uOut: u(0), uHouses: u(0),
    uSkyline: u<THREE.Texture | null>(null), uSkylineBand: u(new THREE.Vector2()),
    uHouseLo: u(Array.from({ length: HOUSES }, () => new THREE.Vector4())), uHouseHi: u(Array.from({ length: HOUSES }, () => new THREE.Vector4())),
  };
  batches: Batch[] = [];
  /** Everything built. */
  readonly box = new THREE.Box3();
  /** The same with what is only seen from there. */
  readonly sight = new THREE.Box3();
  private far: Far | null = null;
  private areas: LoadedArea[] = [];
  /** The shop with the floors over it: one house when the picture is about something outdoors. */
  private shop: House | null = null;
  private fronts: THREE.Box3 | null = null;
  private fresh = true;
  private readonly sun: StreetSun;
  /** What everything that is lit reads beside the shop's own. */
  readonly light: Uniforms;

  /** Damage and blood on what stands and lies there. */
  readonly marks = new MarkTable(STREET_CELLS);
  /** The windows of the street. They need everything that is lit, so the renderer makes them. */
  panes: StreetPanes | null = null;
  /** Where the street's reflections are taken from. */
  probes: StreetProbe[] = [];
  /** What stands in for lowered houses. */
  readonly plans = new Set<Batch>();
  /** Light of the sky and of the houses, on points all over the street. */
  grid: LightGrid | null = null;

  constructor(sun: SunShadow) { this.sun = new StreetSun(sun); this.light = { ...this.sun.uniforms, uOutMin: u(new THREE.Vector3()), uOutCells: u(new THREE.Vector3(1, 1, 1)), uOutPerMetre: u(1) }; }

  async load(world: WorldDefs, areas: readonly Area[], factory: SurfaceFactory, r: THREE.WebGLRenderer): Promise<void> {
    const bakes = await Promise.all(areas.map((a) => loadBake(`${a.base}light/`))), baked = bakes[0] ?? null;
    this.areas = await Promise.all(areas.map((a, i) => loadArea(a, world, factory, r, bakes[i]?.map ?? null)));
    const [W, H, D] = world.room.size, all = this.houses;
    this.box.makeEmpty(); for (const a of this.areas) this.box.union(a.box);
    const over = all.filter((h) => h.with), box = new THREE.Box3(new THREE.Vector3(-W / 2 - 0.33, -0.02, -D / 2 - 0.25), new THREE.Vector3(W / 2 + 0.33, H + 0.25, D / 2 + 0.25));
    for (const h of over) box.union(h.box);
    const plane = u(new THREE.Vector4(0, 1, 0, WHOLE)), foot = [box.min.x, box.max.x].flatMap((x) => [box.min.z, box.max.z].map((z) => new THREE.Vector3(x, 0, z)));
    const shop: House = { id: 'shop', box, down: Math.min(...over.map((h) => h.down), 0.14), with: null, plane, batches: [], plan: null, skirt: null, ring: outline(foot) };
    planOf(shop, factory, 0); this.shop = shop;
    const blocks = [shop, ...all.filter((h) => !h.with)], every = this.box.clone().union(box);
    this.sun.fit(world.room, blocks, every);
    this.probes = streetProbes(blocks, this.box);
    const far = areas[0] ? await loadFar(`${areas[0].base}far/`, factory) : null;
    this.far = far; this.sight.copy(this.box); if (far?.houses) { this.areas[0]!.open.push(far.houses); const g = far.houses.mesh.geometry; g.computeBoundingBox(); this.sight.union(g.boundingBox!); }
    this.uniforms.uSkyline!.value = far?.sky ?? null; (this.uniforms.uSkylineBand!.value as THREE.Vector2).set(...(far?.band ?? [0, 0]));
    this.grid = baked?.grid && baked.at ? { ...baked.at, grid: baked.grid } : skyGrid(blocks, every, world.room);
    (this.light.uOutMin!.value as THREE.Vector3).set(...this.grid.origin); (this.light.uOutCells!.value as THREE.Vector3).set(...this.grid.cells); this.light.uOutPerMetre!.value = 1 / this.grid.step;
    const panes = world.room.panes.filter((p) => p.pos[0] < -W / 2);
    this.fronts = new THREE.Box3();
    for (const p of panes) this.fronts.expandByPoint(new THREE.Vector3(p.pos[0], p.pos[1] - p.size[1] / 2, p.pos[2] - p.size[0] / 2)).expandByPoint(new THREE.Vector3(p.pos[0], p.pos[1] + p.size[1] / 2, p.pos[2] + p.size[0] / 2));
    this.batches = [...planned(shop), ...this.areas.flatMap((a) => [...a.open, ...a.houses.flatMap((h) => [...h.batches, ...planned(h)])])];
    this.marks.place(this.box.min.clone().subScalar(0.25));
    this.panes?.load(areas, world.room.panes.length);
    this.plans.clear(); for (const b of [this.shop, ...all].flatMap(planned)) this.plans.add(b);
    this.uniforms.uHouses!.value = Math.min(HOUSES, 1 + all.filter((h) => !h.with).length);
    this.fresh = true;
  }

  private get houses(): House[] { return this.areas.flatMap((a) => a.houses); }
  /** The picture is about something outdoors: 0 to 1 across a doorway. */
  get out(): number { return this.uniforms.uOut!.value as number; }
  reset(): void { this.fresh = true; }
  /** Share of the shop's own air to draw: it goes with the walls that hold it. */
  get air(): number { return this.about ? THREE.MathUtils.clamp((this.shop!.plane.value.w - 1) / 2, 0, 1) : 1; }

  /** Before anything else of a frame: what the picture is about. Returns the exposure for it. */
  aim(camera: CameraState, room: RoomSpec, ev: number): number {
    const [x, , z] = camera.target, far = Math.max(-room.size[0] / 2 - x, x - room.size[0] / 2, Math.abs(z) - room.size[2] / 2);
    const s = THREE.MathUtils.smoothstep(far, 0.05, 0.75);
    this.uniforms.uOut!.value = s;
    return THREE.MathUtils.lerp(ev, ev + EV - 9.9, s);
  }

  /** Lowers the houses that stand between the lens and what it looks at. `planes` cut the shop's own walls, and hold what the shop alone asks for. */
  stand(camera: CameraState, eye: THREE.Vector3, aspect: number, keep: readonly Vec3[], planes: SurfaceFactory['cutPlanes']): void {
    const lo = this.uniforms.uHouseLo!.value as THREE.Vector4[], hi = this.uniforms.uHouseHi!.value as THREE.Vector4[], own = this.shop!, out = this.about;
    const list = [own, ...this.houses.filter((h) => !h.with)], points = out ? this.inPicture(camera, eye, aspect, keep, list) : [], ease = this.fresh ? 1 : 0.13;
    this.fresh = false;
    list.forEach((h, i) => {
      const top = h.box.max.y + 0.01, blocked = out ? inTheWay(h.box, eye, points) : 0, now = Math.min(h.plane.value.w, top), want = THREE.MathUtils.lerp(top, h.down, blocked * blocked);
      const w = now + (want - now) * ease;
      h.plane.value.w = w < top - 0.02 ? w : WHOLE;
      lo[i]?.set(h.box.min.x, h.box.min.y, h.box.min.z, 0); hi[i]?.set(h.box.max.x, top, h.box.max.z, h.plane.value.w);
    });
    if (out) for (const p of Object.values(planes)) p.value.w = own.plane.value.w;
    for (const h of this.houses) if (h.with) h.plane.value.w = planes[h.with].value.w;
    if (this.far) { const at = new THREE.Vector3(...camera.target), back = eye.clone().sub(at).normalize(); this.far.plane.value.set(back.x, back.y, back.z, back.dot(at)); }
  }

  /** Stands every house up, for reflections that are taken from the street or in the shop. */
  whole(street: boolean): void {
    this.uniforms.uOut!.value = street ? 1 : 0;
    for (const h of [this.shop!, ...this.houses]) h.plane.value.w = WHOLE;
    this.far?.plane.value.set(0, 1, 0, WHOLE);
    for (const v of this.uniforms.uHouseHi!.value as THREE.Vector4[]) v.w = WHOLE;
  }

  /** Draws the sun's map that this picture reads. */
  shine(r: THREE.WebGLRenderer, light: Uniforms, batches: readonly Batch[], holes: number): void { this.sun.render(r, this.about, light, batches, holes); }

  /** Tells what this picture need not draw. Things out of sight still throw shadows. */
  hide(all: readonly Batch[], eye: THREE.Vector3): void {
    const out = this.about, own = this.shop!, height = own.plane.value.w, whole = height > 100, mine = new Set(this.batches);
    for (const a of this.areas) for (const b of a.open) b.unseen = !out && !this.throughFront(b, eye);
    for (const h of [own, ...this.houses]) {
      const w = h.plane.value.w, low = w < h.down + 0.02 || w < h.box.min.y;
      // Lowered all the way, a house is only its plan. From inside the shop only the fronts across the road show.
      if (h.plan) h.plan.unseen = w > h.box.max.y;
      if (h.skirt) h.skirt.unseen = !low;
      for (const b of h.batches) b.unseen = out ? low : h.with ? h.with === 'ceiling' : h.box.max.x > this.fronts!.min.x || !this.throughFront(b, eye);
    }
    for (const b of all) {
      if (mine.has(b)) continue;
      if (b.placement.kind === 'static') { b.unseen = out && (whole ? !this.throughFront(b, eye) && b.cut !== 'west' && b.cut !== 'south' : height < own.down + 0.02 || !b.cut); continue; }
      const side = this.sideOf(b);
      b.unseen = out ? (whole ? side < 0 && !this.throughFront(b, eye) : !!b.bounds && own.box.containsPoint(b.bounds.center)) : side > 0 && !this.throughFront(b, eye);
    }
  }
  private get about(): boolean { return this.out > 0.5; }
  /** -1 for things in the shop, 1 for things outdoors, 0 for both or unknown. */
  private sideOf(b: Batch): number {
    const s = b.bounds; if (!s) return 0;
    const box = this.shop!.box, gap = Math.max(box.min.x - s.center.x, s.center.x - box.max.x, box.min.z - s.center.z, s.center.z - box.max.z);
    return gap > s.radius ? 1 : gap < -s.radius ? -1 : 0;
  }

  /** Points of the picture that nothing should hide: a grid over its middle, held back from the walls behind. */
  private inPicture(camera: CameraState, eye: THREE.Vector3, aspect: number, keep: readonly Vec3[], houses: readonly House[]): THREE.Vector3[] {
    const at = new THREE.Vector3(...camera.target), back = eye.clone().sub(at), reach = back.length(), half = Math.tan(camera.fovY / 2) * reach;
    const right = new THREE.Vector3(0, 1, 0).cross(back).normalize(), up = back.clone().cross(right).normalize(), out = [at, ...keep.map((k) => new THREE.Vector3(...k))];
    for (const x of [-0.7, -0.35, 0, 0.35, 0.7]) for (const y of [-0.55, 0, 0.55]) {
      const way = right.clone().multiplyScalar(x * half * aspect).addScaledVector(up, y * half);
      let t = 1;
      for (const h of houses) t = Math.min(t, enters(h.box, at, way));
      const p = at.clone().addScaledVector(way, t < 1 ? Math.max(t - 0.6 / way.length(), 0) : 1);
      p.y = Math.max(p.y, 0.1); out.push(p);
    }
    return out;
  }

  /** Can this be seen from here through the shop's front windows? Never a wrong no. */
  private throughFront(b: Batch, eye: THREE.Vector3): boolean {
    const f = this.fronts!, x = f.min.x, s = SPHERE;
    if (b.bounds) s.copy(b.bounds);
    else if (b.placement.kind === 'static') { const g = b.mesh.geometry; if (!g.boundingSphere) g.computeBoundingSphere(); s.copy(g.boundingSphere!).applyMatrix4(b.mesh.matrixWorld); }
    else return true;
    const side = Math.sign(eye.x - x);
    // On the same side as the lens it is not seen through anything.
    if ((s.center.x - x) * side > s.radius) return false;
    // Four planes from the eye through the sides of the opening.
    const corners = [[f.min.y, f.min.z], [f.max.y, f.min.z], [f.max.y, f.max.z], [f.min.y, f.max.z]] as const, mid = new THREE.Vector3(x, (f.min.y + f.max.y) / 2, (f.min.z + f.max.z) / 2).sub(eye);
    for (let i = 0; i < 4; i++) {
      const [a, c] = [corners[i]!, corners[(i + 1) % 4]!], n = new THREE.Vector3(x, a[0], a[1]).sub(eye).cross(new THREE.Vector3(x, c[0], c[1]).sub(eye)).normalize();
      if (n.dot(mid) < 0) n.negate();
      if (n.dot(s.center.clone().sub(eye)) < -s.radius) return false;
    }
    return true;
  }
}
const SPHERE = new THREE.Sphere();
const planned = (h: House): Batch[] => [h.plan, h.skirt].filter((b) => b !== null);

/** How far along `way` from `at` a box begins, 1 when it is not met. */
function enters(box: THREE.Box3, at: THREE.Vector3, way: THREE.Vector3): number {
  let from = 0, to = 1;
  for (const k of ['x', 'y', 'z'] as const) {
    const d = way[k], a = box.min[k] - at[k], b = box.max[k] - at[k];
    if (Math.abs(d) < 1e-9) { if (a > 0 || b < 0) return 1; continue; }
    from = Math.max(from, Math.min(a / d, b / d)); to = Math.min(to, Math.max(a / d, b / d));
  }
  return from < to ? from : 1;
}

/** 1 where a box hides any of the points from the eye, falling to 0 as the view clears it by `SOFT`. */
function inTheWay(box: THREE.Box3, eye: THREE.Vector3, points: readonly THREE.Vector3[]): number {
  const c = box.getCenter(new THREE.Vector3()), h = box.getSize(new THREE.Vector3()).multiplyScalar(0.5);
  let least = SOFT;
  for (const p of points) {
    const d = eye.clone().sub(p), n = d.length(), gap = (t: number) => Math.max(Math.abs(p.x + d.x * t - c.x) - h.x, Math.abs(p.y + d.y * t - c.y) - h.y, Math.abs(p.z + d.z * t - c.z) - h.z);
    // The gap falls to one lowest place and rises again. The last metre does not count: standing against a wall hides nobody.
    let a = Math.min(1 / n, 1), b = 1;
    for (let i = 0; i < 18; i++) { const l = a + (b - a) / 3, r = b - (b - a) / 3; if (gap(l) < gap(r)) b = r; else a = l; }
    least = Math.min(least, Math.max(gap((a + b) / 2), 0));
    if (least === 0) break;
  }
  return 1 - THREE.MathUtils.smoothstep(least, 0, SOFT);
}
