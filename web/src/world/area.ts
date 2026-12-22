/** Places around the shop that load beside it. docs/AREAS.md says what an area's package holds. */
import type { PropShape, Quat, RoomSpec, Vec3 } from '../render/frame';

/** Solids that are lifted out of the way together. Lifted, they end at `down`. `with` is the shop's wall they belong to and go with. */
export interface AreaCut { id: string; lo: Vec3; hi: Vec3; down: number; with?: 'west' | 'east' | 'ceiling' }
/** The air a sound out there hangs in: its box, and what each side is made of (x lo, x hi, ground, top, z lo, z hi), null where it is open. */
export interface AreaAir { lo: Vec3; hi: Vec3; faces: readonly (string | null)[] }
/** `also` holds pockets of air beside the first, such as a passage: where two boxes touch at a side that is open in one of them, sound goes through. */
export interface AreaSound extends AreaAir {
  relief: number; also?: readonly AreaAir[];
  /** Walls that stand askew past a gap in the sides, each from `a` to `b` on the ground (x, z), open towards `out`. */
  flanks?: readonly { a: [number, number]; b: [number, number]; out: [number, number]; top: number; mat: string }[];
}
export interface Spawn { pos: Vec3; yaw: number }
export interface AreaSpec {
  id: string;
  /** Ids of solids, or how they begin, that this area draws and stands in for, in the shop and in the areas before it. */
  replaces: readonly string[];
  needs?: readonly string[];
  sound?: AreaSound;
  spawns?: { shooter: Spawn; people: readonly Spawn[] };
  cuts: readonly AreaCut[];
  solids: readonly (Omit<RoomSpec['solids'][number], 'cut'> & { cut?: string | null; look?: string })[];
  /** `corners`, where a pane is no upright rectangle, are u and v from its middle: low left, low right, top right, top left. */
  panes: readonly { id: string; mat: string; pos: Vec3; quat: Quat; size: Vec3; cut?: string | null; look?: string; corners?: readonly (readonly [number, number])[] }[];
  props: readonly { id: string; mesh: string; mat: string; mass: number; pos: Vec3; quat: Quat; shapes?: readonly PropShape[]; carton?: boolean }[];
}
export interface Area extends AreaSpec { /** Folder its pictures and shapes load from, with a slash at the end. */ base: string }

/** The areas named, and before each the ones it needs. */
export async function openAreas(ids: readonly string[]): Promise<Area[]> {
  const open: Area[] = [];
  const add = async (id: string): Promise<void> => {
    if (open.some((a) => a.id === id)) return;
    const base = `${import.meta.env.BASE_URL}areas/${id}/`, r = await fetch(`${base}area.json`);
    if (!r.ok || !r.headers.get('content-type')?.includes('json')) throw new Error(`There is no place called ${id} beside this build.`);
    const spec = (await r.json()) as AreaSpec;
    for (const n of spec.needs ?? []) await add(n);
    open.push({ ...spec, base });
  };
  for (const id of ids) await add(id);
  return open;
}

type Bodies = Pick<AreaSpec, 'replaces' | 'solids' | 'panes' | 'props'>;
/** One room for the simulation. The shop's solids, panes and props come first and keep their numbers but for what an area stands in for. */
export function join(room: RoomSpec, areas: readonly Bodies[]): Omit<RoomSpec, 'solids' | 'panes'> & Pick<AreaSpec, 'solids' | 'panes'> {
  const { solids, panes, props } = areas.reduce<Omit<Bodies, 'replaces'>>((had, a) => {
    const stays = (s: { id: string }) => !a.replaces.some((r) => s.id === r || s.id.startsWith(`${r}_`));
    return { solids: [...had.solids.filter(stays), ...a.solids], panes: [...had.panes, ...a.panes], props: [...had.props, ...a.props] };
  }, room);
  return { ...room, solids, panes, props };
}
