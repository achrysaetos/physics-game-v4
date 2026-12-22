import { createSound, type Sound } from '../audio';
import { createRenderer, type PickResult, type RenderOptions, type Vec3 } from '../render';
import { STEADY } from '../render/quality';
import { brain, Game, type Moment } from '../sim/game';
import { DO, type Deed, type Move } from '../sim/protocol';
import { Crane } from './camera';
import { Controls, SPEEDS } from './controls';
import { measure } from './measure';
import { studio } from './studio';
import { openAreas } from '../world/area';

declare global { interface Window { /** Told about every picture by the tools that play the app. */ seen?: (what: object, canvas: HTMLCanvasElement) => void } }

const base = `${import.meta.env.BASE_URL}assets/`;
const canvas = document.querySelector<HTMLCanvasElement>('#view')!;
const query = new URLSearchParams(location.search);
/** Index of the shooter among the people, and of his chest and head among the segments. */
const ME = 0, CHEST = 3, HEAD = 5;
const WALK = 1.45, HURRY = 2.6;
/** Longest stretch of time one picture may cover, s. The tools ask for more where drawing is slow. */
const LONGEST = Number(query.get('longest') ?? 1 / 30);
/** Pull of the hand tool, N, and the hardest shove, N s. */
const PULL = 900, SHOVE = 90;

if (query.has('studio')) void studio(canvas, base); else if (query.has('measure')) void measure(canvas, base, query); else void play();

async function play(): Promise<void> {
  // 60 pictures a second leave 16.6 ms; the browser and the screen need the rest.
  const renderer = createRenderer(canvas, base, { outside: query.has('world'), ...(query.has('scale') ? {} : { budget: STEADY }) });
  const crane = new Crane(), hands = new Controls(canvas, crane);
  const size = () => renderer.resize(innerWidth, innerHeight, Number(query.get('scale') ?? 1), devicePixelRatio);
  addEventListener('resize', size);
  size();

  const card = document.querySelector<HTMLElement>('#card')!, button = card.querySelector('button')!;
  let held = true;
  const hold = (on: boolean) => { held = on; card.classList.toggle('away', !on); hands.idle = on; if (on) button.focus(); };
  button.onclick = () => hold(false);
  hold(true);
  void renderer.readyPromise.then(() => { canvas.classList.add('open'); button.disabled = false; button.textContent = 'Walk in'; button.focus(); });

  let sound: Sound | null = null;
  void createSound({ seed: (Math.random() * 2 ** 32) >>> 0 }).then((s) => (sound = s), (e) => console.error('No sound:', e));

  // `?world=street` opens a place beside the shop, where this build has it.
  const areas = await openAreas(query.get('world')?.split(',') ?? []);
  let steady = true;
  for (;;) {
    const game = await Game.start(base, null, 1.2, await brain(base), areas);
    if (sound) introduce(sound, game);
    await round(game, () => sound);
  }

  /** One life of the room, until it is reset. */
  async function round(game: Game, ears: () => Sound | null): Promise<void> {
    let speed = 0, paused = false, back = 0, owed = 0, clock = performance.now(), overlay = false, hand: { depth: number; since: number } | null = null, met = false;
    const eye: { on: PickResult | null } = { on: null };
    let picking = false, now: Moment = await game.ask({ run: 0 }, [[DO.steady, ME, +steady]]), view = crane.state();
    for (;;) {
      await new Promise(requestAnimationFrame);
      const t = performance.now(), dt = Math.min(3 * LONGEST, (t - clock) / 1000);
      clock = t;
      const s = ears();
      if (s && !met) { introduce(s, game); met = true; }

      const under = eye.on, deeds: Deed[] = [];
      let single = false, reset = false, act = false;
      const tool = hands.down.has('KeyF');
      for (const key of hands.take()) {
        if (key === 'Space') paused = !paused;
        else if (key === 'Comma') speed = Math.min(SPEEDS.length - 1, speed + 1);
        else if (key === 'Period') { if (paused) single = true; else speed = Math.max(0, speed - 1); }
        else if (/^Digit[1-7]$/.test(key)) { speed = Number(key[5]) - 1; paused = false; }
        else if (key === 'KeyO') overlay = !overlay;
        else if (key === 'KeyB') { steady = !steady; deeds.push([DO.steady, ME, +steady]); act = true; }
        else if (key === 'KeyN') reset = true;
        else if (key === 'KeyH') hold(true);
        else if (key === 'KeyR') { deeds.push([DO.reload, ME]); act = true; }
        else if (key === 'KeyG') { deeds.push([DO.drop, ME]); act = true; }
        else if (key === 'Fire' && tool) {
          const body = under && bodyOf(game, now, under);
          if (under && body) {
            deeds.push([DO.grab, body, ...under.point, PULL]);
            hand = { depth: under.distance, since: t };
            act = true;
          }
        } else if (key === 'Fire') { deeds.push([DO.trigger, ME, 1]); act = true; }
        else if (key === 'Release') {
          if (hand) { deeds.push([DO.release]); hand = null; } else deeds.push([DO.trigger, ME, 0]);
        } else if (key === 'KeyV') {
          const body = under && bodyOf(game, now, under);
          if (under && body) {
            const d = ray(view, 0.5, 0.5, canvas).map((v, k) => (k === 1 ? 0 : v)), n = Math.hypot(...d) || 1;
            deeds.push([DO.shove, body, ...under.point, ...(d.map((v) => (v / n) * SHOVE) as [number, number, number])]);
            act = true;
          }
        }
      }
      if (reset) return;

      // The arrows hold time by the hand: left runs it back, right forward, and letting go leaves it standing.
      const wind = (hands.down.has('ArrowRight') ? 1 : 0) - (hands.down.has('ArrowLeft') ? 1 : 0);
      const rate = SPEEDS[speed]!;
      let move: Move;
      if (wind) {
        if (!back) back = now.tick;
        back = Math.min(now.head, Math.max(now.oldest, back + (wind * dt * rate) / game.step));
        move = { look: back, spacing: Math.max(1, Math.floor(rate / 60 / game.step)) };
        paused = true;
        owed = 0;
      } else {
        back = 0;
        owed += paused || held ? 0 : (dt * rate) / game.step;
        // A machine that cannot keep up gets slower time, never a longer and longer wait.
        const n = single ? 1 : Math.min(Math.floor(owed), Math.ceil(LONGEST / game.step));
        owed = single ? 0 : Math.min(owed - n, 60);
        move = { run: Math.max(0, n) };
      }

      // What is done all the time belongs to the present. In a replay only a new act takes over.
      const present = now.tick >= now.head || act;
      if (!wind && present) {
        const [r, u] = hands.stride, moving = r || u, a = crane.ahead, v = hands.down.has('ShiftLeft') ? HURRY : WALK;
        const crouch = hands.down.has('KeyC') || hands.down.has('ControlLeft') ? 1 : 0;
        const chest = bone(now, ME, CHEST), goal = under?.point;
        const face = goal && Math.hypot(goal[0] - chest[0], goal[2] - chest[2]) > 0.35 ? Math.atan2(goal[0] - chest[0], goal[2] - chest[2]) : heading(now, ME);
        const slow = v * (1 - 0.45 * crouch);
        deeds.unshift([DO.walk, ME, moving ? (Math.sin(a) * u - Math.cos(a) * r) * slow : 0, moving ? (Math.cos(a) * u + Math.sin(a) * r) * slow : 0, face, crouch]);
        if (goal) deeds.unshift([DO.aim, ME, ...goal, tool || hand ? 0 : 1]);
        if (hand) {
          const d = ray(view, hands.x, hands.y, canvas);
          deeds.push([DO.haul, ...(view.position.map((p, k) => p + d[k]! * hand!.depth) as [number, number, number])]);
        }
      }

      // The next moment is worked out while this one is drawn.
      const next = game.ask(move, wind || !present ? deeds.filter(() => act) : deeds, overlay);
      const chest = bone(now, ME, CHEST), to = under?.point;
      // The room stays in view when wide; close up the lens goes where the eye does.
      const lead = to ? 0.34 : 0, mid = chest.map((c, k) => c + ((to?.[k] ?? c) - c) * lead) as [number, number, number];
      if (crane.tall > 4) mid[1] = Math.min(mid[1], 1.1);
      view = crane.update(dt, mid, crane.tall < 3 && to ? to : null);
      const options: RenderOptions = { keep: [chest, bone(now, ME, HEAD)], overlay: overlay && now.overlay ? { lines: now.overlay } : null };
      renderer.render(now.frame, view, options);
      window.seen?.({ tick: now.tick, head: now.head, aim: under?.point, view, yaw: crane.yaw, tall: crane.tall, hit: under?.hit, cost: now.cost }, canvas);
      s?.frame(now.frame, view, wind < 0 || held ? 0 : rate);
      if (!picking) {
        picking = true;
        void renderer.pickLater(hands.x * canvas.clientWidth, hands.y * canvas.clientHeight).then((p) => { picking = false; if (p) eye.on = p; }, () => (picking = false));
      }
      now = await next;
    }
  }
}

function introduce(sound: Sound, game: Game): void {
  sound.setRoom(game.room);
  sound.setProps(game.props.slice(0, game.room.props.length));
  sound.setPeople(game.builds);
  sound.nameGunSounds(-1, game.gunSounds);
}

function bodyOf(game: Game, now: Moment, p: PickResult): number | null {
  if (p.hit.kind === 'prop') return now.ids[p.hit.index] ?? null;
  if (p.hit.kind === 'person') return game.segments[p.hit.index]?.[p.hit.segment] ?? null;
  return null;
}
function bone(now: Moment, person: number, seg: number): Vec3 { const b = now.frame.people[person]!.bones, i = seg * 7; return [b[i]!, b[i + 1]!, b[i + 2]!]; }
function heading(now: Moment, person: number): number {
  const b = now.frame.people[person]!.bones, [x, y, z, w] = [b[3]!, b[4]!, b[5]!, b[6]!];
  return Math.atan2(2 * (x * z + w * y), 1 - 2 * (x * x + y * y));
}

/** Direction of the sight line through a point of the picture, 0 to 1 across and down. */
export function ray(view: { position: Vec3; target: Vec3; fovY: number }, x: number, y: number, el: { clientWidth: number; clientHeight: number }): [number, number, number] {
  const f = [0, 1, 2].map((k) => view.target[k]! - view.position[k]!), n = Math.hypot(...f), [fx, fy, fz] = f.map((v) => v / n) as [number, number, number];
  const rn = Math.hypot(fx, fz) || 1, rx = -fz / rn, rz = fx / rn;
  const u = [-rz * fy, rz * fx - rx * fz, rx * fy];
  const h = Math.tan(view.fovY / 2), a = (2 * x - 1) * h * (el.clientWidth / el.clientHeight), b = (1 - 2 * y) * h;
  const d = [fx + rx * a + u[0]! * b, fy + u[1]! * b, fz + rz * a + u[2]! * b], m = Math.hypot(...d);
  return [d[0]! / m, d[1]! / m, d[2]! / m];
}
