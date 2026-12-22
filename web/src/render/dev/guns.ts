import type { CameraState } from '../frame';

interface GunSpec { id: string; parts: { id: string; node: string }[] }
interface PoseFrame { t: number; gun: number[]; parts: Record<string, number[]>; rounds: [number, number[]][] }

const specs = import.meta.glob<GunSpec>('../../../../spec/{pistol,carbine,shotgun}.json', { import: 'default', eager: true });
export const gunDefs = Object.values(specs).map((s) => ({ id: s.id, parts: s.parts.map((p) => p.node) }));
const partIds = new Map(Object.values(specs).map((s) => [s.id, s.parts.map((p) => p.id)]));

type V3 = [number, number, number];
/** The gun stands where a shooter by the storefront holds it, turned about the vertical so that its muzzle points toward +x at 90 degrees. */
const PLACE: V3 = [-3.9, 1.43, 0.1];
let place = PLACE, sin = 1, cos = 0, half = [Math.SQRT1_2, Math.SQRT1_2] as [number, number];
const out = (p: readonly number[]): V3 => [place[0] + p[0]! * cos + p[2]! * sin, place[1] + p[1]!, place[2] - p[0]! * sin + p[2]! * cos];
const pose = (p: readonly number[]): number[] => {
  const [x, y, z, w] = p.slice(3) as [number, number, number, number], [s, c] = half;
  return [...out(p), c * x + s * z, c * y + s * w, c * z - s * x, c * w - s * y];
};

/** `gun=<id>:<scene>:<frame>:<degrees>:<x,y,z>` in the query, the place only if it is another: one moment of what `cargo run --example poses` wrote to /tmp/render/guns/<id>/<scene>.json. */
export async function gunMoment(q: string): Promise<{ index: number; view: Float32Array; rounds: number[] }> {
  const [id = 'pistol', scene = 'cycle', at = '0', turn = '90', where] = q.split(':'), a = Number(turn) * Math.PI / 180, index = gunDefs.findIndex((g) => g.id === id);
  place = where ? where.split(',').map(Number) as V3 : PLACE;
  sin = Math.sin(a); cos = Math.cos(a); half = [Math.sin(a / 2), Math.cos(a / 2)];
  const { frames } = (await fetch(`/@fs/tmp/render/guns/${id}/${scene}.json`).then((r) => r.json())) as { frames: PoseFrame[] };
  const f = frames[Number(at)]!, gone = [0, -50, 0, 0, 0, 0, 1];
  const view = new Float32Array([[0, 0, 0, 0, 0, 0, 1], ...partIds.get(id)!.map((n) => f.parts[n] ?? gone)].flatMap(pose));
  return { index, view, rounds: f.rounds.flatMap(([kind, p]) => [kind, ...pose(p), 0]) };
}

/** `gun:<x,y,z>/<x,y,z>/<width>`: eye and target in gun axes and mm, and the width of the picture there. */
export function gunView(name: string, aspect: number): CameraState | null {
  const shot = name.startsWith('gun/') ? name.slice(4).split('/') : null;
  if (!shot) return null;
  const [eye, to] = shot.slice(0, 2).map((p) => p.split('_').map((v) => Number(v) / 1000) as V3) as [V3, V3];
  const far = Math.hypot(eye[0] - to[0], eye[1] - to[1], eye[2] - to[2]);
  return { position: out(eye), target: out(to), fovY: 2 * Math.atan(Number(shot[2]) / 2000 / aspect / far), fStop: 0 };
}
