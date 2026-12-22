import { createRenderer, type CameraState, type FrameInput, type Vec3 } from '../render';
import { STEADY, TIERS } from '../render/quality';
import { brain, Game, type Moment, type Spot } from '../sim/game';
import { DO, type Deed } from '../sim/protocol';
import { Crane } from './camera';

interface Scene {
  name: string;
  people: Spot[] | null;
  /** Empty cases laid on the floor for the picture only. */
  litter?: number;
  deeds(t: number, was: number): Deed[];
  view: { at: Vec3; yaw: number; tilt: number; tall: number };
}
interface Played { gaps: number[]; draws: number[]; waits: number[]; sims: number[]; took: number[]; levels: number[] }

const LONGEST = 1 / 30, SECONDS = 9, PICTURES = 24;
/** An act that falls between two pictures is done in the second. */
const due = (t: number, was: number, at: number, deed: Deed): Deed[] => (was < at && at <= t ? [deed] : []);

const WIDE = { at: [1.6, 0.8, 0], yaw: -0.72, tilt: 0.62, tall: 5.6 } as const;
const SCENES: Scene[] = [
  { name: 'Five people standing', people: null, deeds: () => [], view: WIDE },
  {
    name: 'Under fire', people: null, view: WIDE,
    deeds: (t, was) => [[DO.aim, 0, t < 2 ? 5.6 : 2.9, 1.4, t < 2 ? -1.3 : -0.4, 1], ...[1, 1.4, 1.8, 2.6, 3, 3.4, 4.4, 4.8, 5.2, 6.2].flatMap((at) => [...due(t, was, at, [DO.trigger, 0, 1]), ...due(t, was, at + 0.1, [DO.trigger, 0, 0])])],
  },
  {
    name: 'Ten bodies, 500 cases, broken glass', litter: 500, view: { at: [-1, 0.4, 0], yaw: -0.72, tilt: 0.7, tall: 4.2 },
    people: Array.from({ length: 10 }, (_, i) => ({ id: `p0${(i % 5) + 1}`, at: [-3.5 + (i % 5) * 1.3, 0, -1.6 + Math.floor(i / 5) * 1.6], yaw: i, limp: true })),
    deeds: (t, was) => due(t, was, 0.5, [DO.shot, -5, 1.2, 2.7, 1, 0, 0.02]),
  },
];

/** Plays the hard scenes by itself, times them on this machine and shows the numbers to copy. Nothing is sent anywhere. */
export async function measure(canvas: HTMLCanvasElement, base: string, query: URLSearchParams): Promise<void> {
  const card = document.querySelector<HTMLElement>('#card')!, seconds = Number(query.get('measure')) || SECONDS, pictures = Number(query.get('pictures')) || PICTURES;
  const note = document.createElement('p'), button = document.createElement('button');
  note.style.cssText = 'max-width:34em;margin:0';
  note.textContent = 'This plays three scenes by itself and times them. It takes about two minutes. Plug the computer in, keep this window in front and large, and leave the mouse alone until the numbers show.';
  button.textContent = 'Start';
  card.replaceChildren(note, button);
  card.classList.remove('away');
  button.focus();
  await new Promise((go) => (button.onclick = go));
  card.classList.add('away');

  const opened = performance.now(), renderer = createRenderer(canvas, base, { budget: STEADY }), gl = renderer.three.getContext() as WebGL2RenderingContext;
  renderer.resize(innerWidth, innerHeight, 1, devicePixelRatio);
  const lines: string[] = [], say = (s = '') => lines.push(s), learned = await brain(base);
  const about = gl.getExtension('WEBGL_debug_renderer_info'), refresh = await idle();
  let loaded = false;
  try {
    for (const scene of query.has('only') ? [SCENES[Number(query.get('only'))]!] : SCENES) {
      const game = await Game.start(base, scene.people, 1.2, learned), crane = new Crane();
      crane.set(scene.view);
      const view = crane.state(), kept: FrameInput[] = [];
      const now = await game.ask({ run: 0 });
      renderer.render(now.frame, view);
      await renderer.loading;
      canvas.classList.add('open');
      if (!loaded) {
        loaded = true;
        say(navigator.userAgent);
        say(String(gl.getParameter(about ? about.UNMASKED_RENDERER_WEBGL : gl.RENDERER)));
        say(`window ${innerWidth} x ${innerHeight}, ${devicePixelRatio} screen pixels each, canvas ${canvas.width} x ${canvas.height}, screen ${(1000 / refresh).toFixed(0)} a second`);
        say(`opened in ${((performance.now() - opened) / 1000).toFixed(0)} s, starts at level ${renderer.state.level}, packed textures ${renderer.state.packed ? 'yes' : 'NO'}`);
      }
      const p = await play(scene, game, now, view, (f) => { kept.push(f); if (kept.length > 2) kept.shift(); });
      say(`\n${scene.name}`);
      say(`  pictures a second   ${((1000 * p.gaps.length) / p.gaps.reduce((a, b) => a + b, 0)).toFixed(1)},  more than one screen late ${((100 * p.gaps.filter((g) => g > refresh * 1.5).length) / p.gaps.length).toFixed(0)} %`);
      say(`  between pictures    ${spread(p.gaps)}`);
      say(`  main thread, draw   ${spread(p.draws)}`);
      say(`  wait for simulation ${spread(p.waits)}`);
      say(`  simulation          ${spread(p.sims)}`);
      say(`  picture, begun to done ${spread(p.took)}`);
      say(`  quality levels      ${TIERS.map((_, k) => [k, p.levels.filter((l) => l === k).length / p.levels.length] as const).filter(([, s]) => s > 0).map(([k, s]) => `${k}: ${(100 * s).toFixed(0)} %`).join(', ')}`);
      await new Promise(requestAnimationFrame);
      for (const level of [0, 2, 4, 6]) { const s = renderer.time(kept, view, level, pictures); say(`  whole picture, level ${level}  ${spread(s.whole)}   one after another ${s.flow.toFixed(1)}   ${s.width} x ${s.height}, ${s.draws} draws, ${Math.round(s.triangles / 1000)}k triangles`); }
      for (const level of [0, 3]) say(`  parts at level ${level}:  ${[...renderer.time(kept, view, level, Math.ceil(pictures / 2), true).parts].sort((a, b) => b[1] - a[1]).map(([k, ms]) => `${k} ${ms.toFixed(1)}`).join(', ')}`);
      say(`  shapes, on this thread and done:  ${renderer.dissect(Math.ceil(pictures / 2)).map((d) => `${d.name} ${d.asked.toFixed(1)} ${d.done.toFixed(1)}`).join('; ')}`);
      say(`  held                ${renderer.three.info.memory.textures} textures, ${renderer.three.info.memory.geometries} shapes`);
      game.close();
    }
  } catch (e) { say(`\nStopped: ${e instanceof Error ? e.stack ?? e.message : String(e)}`); }
  say(`\nmiddle / one in ten / one in a hundred / worst, all in ms`);

  const text = lines.join('\n'), out = document.createElement('pre'), copy = document.createElement('button');
  out.id = 'numbers'; out.textContent = text;
  out.style.cssText = 'margin:0;max-width:92vw;max-height:74vh;overflow:auto;white-space:pre-wrap;font:12px/1.5 ui-monospace,monospace;color:#f2ede3;user-select:text';
  copy.textContent = 'Copy the numbers';
  copy.onclick = () => void navigator.clipboard.writeText(text).then(() => (copy.textContent = 'Copied'), () => getSelection()?.selectAllChildren(out));
  card.replaceChildren(out, copy);
  card.classList.remove('away');

  /** The loop of the game, without a player. */
  async function play(scene: Scene, game: Game, now: Moment, view: CameraState, keep: (f: FrameInput) => void): Promise<Played> {
    const p: Played = { gaps: [], draws: [], waits: [], sims: [], took: [], levels: [] }, cases = litter(scene.litter ?? 0);
    let owed = 0, t = 0, clock = performance.now();
    for (const until = clock + seconds * 1000; clock < until;) {
      await new Promise(requestAnimationFrame);
      const at = performance.now(), gap = at - clock, was = t;
      clock = at;
      owed += Math.min(3 * LONGEST, gap / 1000) / game.step;
      const n = Math.min(Math.floor(owed), Math.ceil(LONGEST / game.step));
      owed = Math.min(owed - n, 60);
      t += n * game.step;
      const next = game.ask({ run: n }, scene.deeds(t, was)), frame = cases.length ? { ...now.frame, rounds: join(now.frame.rounds, cases) } : now.frame, from = performance.now();
      renderer.render(frame, view, {});
      const drawn = performance.now();
      if (!now.frame.paused) keep(copyOf(frame));
      now = await next;
      p.gaps.push(gap); p.draws.push(drawn - from); p.sims.push(now.cost); p.levels.push(renderer.state.level);
      p.waits.push(Math.max(0, performance.now() - drawn));
      p.took.push(renderer.pace.took);
    }
    return p;
  }
}

/** Milliseconds between two pictures of an idle page. */
async function idle(): Promise<number> {
  const gaps: number[] = [];
  for (let k = 0, last = 0; k < 40; k++) { const t = await new Promise<number>(requestAnimationFrame); if (last) gaps.push(t - last); last = t; }
  return at(gaps, 0.5);
}
const at = (ms: readonly number[], q: number): number => { const s = [...ms].sort((a, b) => a - b); return s[Math.min(s.length - 1, Math.floor(q * s.length))] ?? NaN; };
const spread = (ms: readonly number[]): string => [0.5, 0.9, 0.99, 1].map((q) => at(ms, q).toFixed(1).padStart(6)).join(' /');

function litter(n: number): Float32Array {
  const hash = (i: number) => { const x = Math.sin(i * 127.1) * 43758.5453; return x - Math.floor(x); };
  return Float32Array.from(Array.from({ length: n }, (_, i) => { const a = hash(i + 0.3) * Math.PI; return [1, -4.6 + hash(i) * 6.4, 0.005, -2.6 + hash(i + 0.7) * 4.6, 0, Math.sin(a), 0, Math.cos(a), 0]; }).flat());
}
function join(a: Float32Array, b: Float32Array): Float32Array { const all = new Float32Array(a.length + b.length); all.set(a); all.set(b, a.length); return all; }
/** The simulation uses its arrays again; the world and the scars are known by identity and stay. */
function copyOf(f: FrameInput): FrameInput {
  const own = <T>(v: T): T => (ArrayBuffer.isView(v) ? (v as unknown as Float32Array).slice() as T : v);
  const each = <T extends object>(o: T): T => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, own(v)])) as T;
  return { ...each(f), people: f.people.map(each), guns: f.guns.map(own), air: f.air && each(f.air) };
}
