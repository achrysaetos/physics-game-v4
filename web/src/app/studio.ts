import { airOf, soundOf } from '../audio/areas';
import { earPosition } from '../audio/ears';
import { createRenderer, type CameraState, type Renderer, type RenderOptions, type Vec3 } from '../render';
import { openAreas } from '../world/area';
import { brain, Game, type Moment, type Spot } from '../sim/game';
import { DO, type Cue, type Deed, type Stand } from '../sim/protocol';
import { Crane } from './camera';

type Point = Vec3 | { who: number; seg: number; off?: Vec3 };
/** One thing done at `t` seconds, or again and again until `to`. Points may sit on a person. */
interface Act { t: number; to?: number; do: keyof typeof DO; who?: number; at?: Point; args?: number[] }
interface Pose { t: number; at: Point; yaw: number; tilt: number; tall: number; sharp?: Point }

/** A scripted scene: everything in simulated seconds since the room was opened. The same take gives the same pictures. */
export interface Take {
  /** Places beside the shop that are part of it. */
  areas?: string[];
  people?: Spot[];
  /** Pump guns on stands. Acts name them with `who`, from 0. */
  stands?: Stand[];
  settle?: number;
  acts: Act[];
  /** The camera moves smoothly from one pose to the next. */
  camera: Pose[] | { position: Vec3; target: Vec3; fovY: number; fStop?: number };
  /** Moments to draw. `every` may change on the way: [from when, how far apart]. */
  from: number; to: number; every: number | [t: number, every: number][];
  /** Single pictures, each from its own side, in place of a film. */
  stills?: Pose[];
  /** Jittered pictures averaged for every one shown. Without it each picture leans on the ones before. */
  samples?: number;
  options?: RenderOptions;
  overlay?: boolean;
}

interface Studio {
  open(take: Take, w: number, h: number): Promise<{ times: number[]; step: number }>;
  /** Draws the next moment and gives it back as a picture, or null when only the clock should move on. */
  next(type: 'jpeg' | 'png' | null): Promise<{ picture: string | null; time: number; cost: number; notes: Notes }>;
  /** The moment itself, for `scene=moment` on the renderer's own page. */
  moment(): Moment['frame'];
  /** Everything there was to hear and who could make it, for the offline sound renderer. */
  score(): unknown;
}
interface Notes { /** ms of simulation for this picture. */ sim: number; ankles: number[]; chest: number[] }

declare global { interface Window { studio?: Studio } }

/** Between how often a repeated act is done again, s. */
const AGAIN = 1 / 60;

export async function studio(canvas: HTMLCanvasElement, base: string): Promise<void> {
  canvas.style.cssText = 'width:auto;height:auto';
  let renderer: Renderer;
  let game: Game, take: Take, now: Moment, cues: Cue[] = [], begun = 0, still = 0, times: number[] = [], warm = false, worked = 0;
  const heard: number[][] = [], ears: number[][] = [];
  const crane = new Crane();

  const place = (p: Point): [number, number, number] => {
    if (!('who' in p)) return [...p];
    const b = now.frame.people[p.who]!.bones, o = p.off ?? [0, 0, 0];
    return [b[p.seg * 7]! + o[0], b[p.seg * 7 + 1]! + o[1], b[p.seg * 7 + 2]! + o[2]];
  };
  const camera = (t: number): CameraState => {
    const c = take.stills ? [take.stills[still]!] : take.camera;
    if (!Array.isArray(c)) return c;
    const k = Math.max(0, c.filter((p) => p.t <= t).length - 1), a = c[k]!, b = c[k + 1] ?? a;
    const u = b === a ? 0 : (t - a.t) / (b.t - a.t), s = Math.max(0, u * u * (3 - 2 * u)), mix = (x: number, y: number) => x + (y - x) * s;
    const [pa, pb] = [place(a.at), place(b.at)];
    crane.set({ at: [0, 1, 2].map((j) => mix(pa[j]!, pb[j]!)) as unknown as Vec3, yaw: mix(a.yaw, b.yaw), tilt: mix(a.tilt, b.tilt), tall: Math.exp(mix(Math.log(a.tall), Math.log(b.tall))) });
    const view = crane.state();
    if (!a.sharp) return view;
    const p = place(a.sharp), d = [0, 1, 2].map((j) => view.target[j]! - view.position[j]!), n = Math.hypot(...d);
    return { ...view, focus: [0, 1, 2].reduce((f, j) => f + ((p[j]! - view.position[j]!) * d[j]!) / n, 0) };
  };
  const run = async (tick: number) => {
    const n = tick - (now.tick - begun), mine: Cue[] = [];
    while (cues.length && cues[0]!.after < tick) { const c = cues.shift()!; mine.push({ ...c, after: Math.max(0, c.after - (tick - n)) }); }
    now = await game.ask({ run: n, cues: mine }, [], take.overlay);
    worked += now.cost;
    const e = now.frame.events, from = (tick - n) * game.step;
    for (let k = 0; k + 16 <= e.length; k += 16) heard.push([e[k]!, from + e[k + 1]!, ...e.slice(k + 2, k + 16)]);
  };

  window.studio = {
    async open(t, w, h) {
      take = t;
      renderer = createRenderer(canvas, base, { compress: 'none', outside: !!t.areas?.length });
      renderer.resize(w, h, 1);
      game = await Game.start(base, t.people ?? null, t.settle ?? 1.2, await brain(base), await openAreas(t.areas ?? []), t.stands);
      now = await game.ask({ run: 0 });
      begun = now.tick;
      times = t.stills ? t.stills.map((p) => p.t) : moments(t);
      cues = t.acts.flatMap((a) => {
        const at = a.at ?? [0, 0, 0], p = 'who' in at ? at.off ?? [0, 0, 0] : at;
        const deed: Deed = [DO[a.do], a.who ?? 0, ...(a.at ? p : []), ...(a.args ?? [])], on = 'who' in at ? { on: { person: at.who, segment: at.seg } } : {};
        const times = [a.t];
        while (a.to !== undefined && times.at(-1)! + AGAIN < a.to) times.push(times.at(-1)! + AGAIN);
        return times.map((s) => ({ after: Math.round(s / game.step), deed, ...on }));
      }).sort((a, b) => a.after - b.after);
      // The first picture makes the renderer load the room.
      renderer.render(now.frame, camera(0), t.options);
      await renderer.readyPromise;
      canvas.classList.add('open');
      return { times: [...times], step: game.step };
    },
    async next(type) {
      const t = times.shift()!, tick = Math.round(t / game.step);
      if (!warm && !take.samples && type) {
        // A picture leans on the ones before it, so the first needs some.
        warm = true;
        const gap = Math.max(1, Math.round((times[0]! - t) / game.step));
        for (let k = 8; k > 0; k--) if (tick - k * gap >= 0) { await run(tick - k * gap); draw(); }
      }
      if (!warm && !type && times.length) {
        // The first of the kept moments must not hold the flashes of all the time that was skipped.
        warm = true;
        const gap = Math.max(1, Math.round((times[0]! - t) / game.step));
        if (tick > gap) await run(tick - gap);
      }
      await run(tick);
      const eye = camera((now.tick - begun) * game.step);
      ears.push([...earPosition(eye, game.room.size, airOf(game.areas)), ...[0, 1, 2].map((j) => eye.target[j]! - eye.position[j]!)]);
      const t0 = performance.now();
      let picture: string | null = null;
      if (type) { draw(); picture = canvas.toDataURL(`image/${type}`, 0.93); }
      if (still + 1 < (take.stills?.length ?? 0)) still++;
      const sim = worked;
      worked = 0;
      const feet = now.frame.people.map((p) => p.bones);
      return { picture, time: t, cost: performance.now() - t0, notes: { sim, ankles: feet.flatMap((b) => [b[16 * 7 + 1]!, b[19 * 7 + 1]!]), chest: feet.map((b) => b[3 * 7 + 1]!) } };
    },
    moment: () => now.frame,
    score: () => ({
      room: game.room, ...(game.areas.length && { areas: game.areas.map(soundOf) }), ears, people: game.builds.map((b) => ({ id: b.id, height: b.height, mass: b.mass, female: b.sex === 'f' })),
      gun_sounds: game.gunSounds.map((s) => s.name), props: game.props, events: heard,
    }),
  };

  function draw(): void {
    const t = (now.tick - begun) * game.step, view = camera(t), options: RenderOptions = { keep: [view.target], ...take.options, ...(take.overlay && now.overlay ? { overlay: now.overlay } : {}) };
    if (take.samples) renderer.capture(now.frame, view, { ...options, samples: take.samples });
    else renderer.render(now.frame, view, options);
  }
}

function moments(t: Take): number[] {
  const list: number[] = [], every = typeof t.every === 'number' ? [[t.from, t.every] as const] : t.every;
  for (let at = t.from; at <= t.to + 1e-9; at += every.findLast((e) => e[0] <= at + 1e-9)![1]) list.push(at);
  return list;
}
