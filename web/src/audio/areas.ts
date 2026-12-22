import type { Vec3 } from '../render/frame';
import type { AreaAir, AreaSpec } from '../world/area';

/** Every pocket of air out there: the street, and what opens off it. */
export function airOf(areas: readonly Pick<AreaSpec, 'sound'>[]): AreaAir[] {
  return areas.flatMap((a) => (a.sound ? [a.sound, ...(a.sound.also ?? [])] : []));
}

/** What the sound engine reads of a place: its air, and everything in it that sounds, in the simulation's order. */
export function soundOf({ sound, solids, panes, props }: Pick<AreaSpec, 'sound' | 'solids' | 'panes' | 'props'>) {
  return {
    sound,
    solids: solids.map(({ mat, size, pos, quat, points, look }) => ({ mat, size, pos, quat, points, look })),
    panes: panes.map(({ mat, pos, quat, size }) => ({ mat, pos, quat, size })),
    props: props.map(({ mat, mass, shapes }) => ({ mat, mass, shapes })),
  };
}

/** The shop as a pocket of air like the others. */
export const shopAir = (size: Vec3): AreaAir => ({ lo: [-size[0] / 2, 0, -size[2] / 2], hi: [size[0] / 2, size[1], size[2] / 2], faces: ['w', 'e', 'floor', 'ceiling', 'n', 's'] });

/** How far a point lies outside a box in plan, m, below zero inside it. */
export const beyond = ({ lo, hi }: AreaAir, p: Vec3) => Math.max(lo[0] - p[0], p[0] - hi[0], lo[2] - p[2], p[2] - hi[2]);
