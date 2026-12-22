import { createSound, type Sound } from '../audio';
import { createRenderer, type PickResult, type RenderOptions, type Vec3 } from '../render';
import { STEADY } from '../render/quality';
import { brain, Game, type Moment } from '../sim/game';
import { DO, type Deed } from '../sim/protocol';
import { Diary } from './diary';
import { CLOSE, Crane, nearSkin } from './camera';
import { Controls } from './controls';
import { Mark, posesOf, type Poses, type Spot } from './cursor';
import { Grip } from './grip';
import { measure } from './measure';
import { Reins } from './reins';
import { dot, length, seen, sight, sub, unit, type Sight } from './space';
import { studio } from './studio';
import { openAreas } from '../world/area';

declare global { interface Window { /** Told about every picture by the tools that play the app. */ seen?: (what: object, canvas: HTMLCanvasElement, frame: Moment['frame']) => void } }

const base = `${import.meta.env.BASE_URL}assets/`;
const canvas = document.querySelector<HTMLCanvasElement>('#view')!;
const query = new URLSearchParams(location.search);
/** Index of the shooter among the people, and of his chest and hands among the segments. */
const ME = 0, CHEST = 3, HANDS = [9, 13] as const;
/** Hips, chest, head and knees: the pointer is at somebody when it is near one of them. */
const AT = [0, 3, 5, 15, 19] as const;
const WALK = 1.45, HURRY = 2.6;
/** The wall in front of a thing he had hold of stays away while the pointer is this near to it, as a share of the picture's height. */
const LINGERS = 0.3;
/** Whoever the pointer comes this near to is not hidden by anything, m across the picture, and stays so until it is this far off. */
const NEAR = 0.35, OFF = 0.7;
/** Within this share of the picture's height the pointer is on his gun, which is a few pixels long from afar. */
const ON_GUN = 0.03;
/** Real seconds after which a pointer that moves less than `SLOW` a picture means what it is on, and how far it goes before a zoom is about something else, as shares of the picture's height. */
const RESTS = 0.15, SLOW = 0.002, LEAVES = 0.04;
/** The graphics card may still be answering for this many pictures while the next is asked about. */
const ANSWERS = 3;
/** Tools that only need to know what happens draw everything coarser than anyone should see it. */
const DETAIL = Number(query.get('detail') ?? 1);
/** Longest stretch of time one picture may cover, s. The tools ask for more where drawing is slow. */
const LONGEST = Number(query.get('longest') ?? 1 / 30);

if (query.has('studio')) void studio(canvas, base); else if (query.has('measure')) void measure(canvas, base, query); else void play();

async function play(): Promise<void> {
  // 60 pictures a second leave 16.6 ms; the browser and the screen need the rest.
  const renderer = createRenderer(canvas, base, { outside: query.has('world'), ...(query.has('scale') ? { compress: query.has('raw') ? 'none' : 'pack', rehearse: !query.has('plain') } : { budget: STEADY }) });
  const diary = query.has('diary') ? new Diary(renderer.three) : null;
  const crane = new Crane(), hands = new Controls(canvas, crane);
  const size = () => renderer.resize(innerWidth, innerHeight, Number(query.get('scale') ?? 1), devicePixelRatio);
  addEventListener('resize', size);
  size();

  const card = document.querySelector<HTMLElement>('#card')!, button = card.querySelector('button')!;
  let held = true;
  const hold = (on: boolean) => { held = on; card.classList.toggle('away', !on); hands.idle = on; if (on) button.focus(); else button.blur(); };
  button.onclick = () => hold(false);
  hold(true);
  void renderer.readyPromise.then(() => { canvas.classList.add('open'); button.disabled = false; button.textContent = 'Walk in'; button.focus(); });

  let sound: Sound | null = null;
  void createSound({ seed: (Math.random() * 2 ** 32) >>> 0 }).then((s) => (sound = s), (e) => console.error('No sound:', e));

  // `?world=street` opens a place beside the shop, where this build has it.
  const areas = await openAreas(query.get('world')?.split(',') ?? []);
  for (;;) {
    const game = await Game.start(base, null, 1.2, await brain(base), areas);
    if (sound) introduce(sound, game);
    hands.take();
    try { await round(game, () => sound); } finally { game.close(); }
    crane.home();
  }

  /** One life of the room, until it is reset. */
  async function round(game: Game, ears: () => Sound | null): Promise<void> {
    const reins = new Reins(game.step, LONGEST), grip = new Grip(game.room);
    /** What is under the pointer, the last thing there that is not himself, where that was when the pointer last rested, what was zoomed in on, and what the hand touched. */
    const under = new Mark(), aim = new Mark(), meant = new Mark(), close = new Mark(), touched = new Mark();
    let now: Moment = await game.ask({ run: 0 }), drawn = now, view = crane.state();
    let overlay = false, firing = false, away = false, met = false, resting = false, looks = false, clock = performance.now();
    let asked = 0, answered = 0, last = [hands.x, hands.y], from = last, rests = 0, lens = crane.goal;
    /** Whom the pointer is at, and who was hit last. */
    let pointed = -1, struck = -1;

    const find = (p: PickResult | null, at: Poses) => {
      if (!p) return under.clear();
      under.set({ hit: p.hit, point: [...p.point], normal: [...p.normal] }, at);
      if (!resting && !mine(p, at)) aim.set({ hit: p.hit, point: [...p.point], normal: [...p.normal] }, at);
    };

    for (;;) {
      await new Promise(requestAnimationFrame);
      const t = performance.now(), dt = Math.min(3 * LONGEST, (t - clock) / 1000), s = ears(), { down } = hands;
      clock = t;
      if (s && !met) { introduce(s, game); met = true; }

      const presses = hands.take(), aspect = canvas.clientWidth / canvas.clientHeight, winding = down.has('ArrowLeft') || down.has('ArrowRight');
      // What is done by hand is done to exactly what the last picture shows there.
      if (presses.some((p) => p.down && (p.key === 'Fire' || p.key === 'KeyV'))) { resting = hands.steering || down.has('KeyF') || grip.busy || looks; find(renderer.pick(hands.x * canvas.clientWidth, hands.y * canvas.clientHeight), posesOf(drawn.frame)); answered = asked; }
      const poses = posesOf(now.frame), eye = sight(view, hands.x, hands.y, aspect), tool = down.has('KeyF');
      const spot = under.slide(poses, eye, crane.tall), chest = bone(now, ME, CHEST), riding = close.spot(poses);
      const gun = ownGun(poses), self = riding !== null && mine(riding, poses), off = ([x, y]: readonly number[]) => Math.hypot((x! - hands.x) * aspect, y! - hands.y);
      const onGun = gun !== null && off(seen(view, gun.point, aspect)) < ON_GUN && !inSights(gun, meant.spot(poses), eye) && !(spot?.hit.kind === 'person' && spot.hit.index !== ME);
      rests = off(last) > SLOW ? 0 : rests + dt;
      last = [hands.x, hands.y];
      // Turning the view, using the hand or looking at his own gun leaves his aim where it is.
      looks = onGun || self;
      resting = hands.steering || tool || grip.busy || looks;
      const target = resting ? aim.spot(poses) : aim.slide(poses, eye, crane.tall), goal = target?.point;
      if (target && !resting && rests > RESTS) meant.set(target, poses);
      const handled = touched.spot(poses), subject = riding && off(from) < LEAVES ? riding : onGun ? gun : spot;

      const acts: Deed[] = [];
      let reset = false;
      for (const { key, down: on } of presses) {
        if (!on) {
          if (key === 'Fire' && firing) { firing = false; acts.push([DO.trigger, ME, 0]); }
          if (key === 'Fire' && grip.holding || key === 'KeyV' && grip.busy) acts.push(grip.release());
        } else if (key === 'KeyH' || key === 'Escape') hold(!held);
        else if (key === 'KeyN') reset = true;
        else if (key === 'KeyO') overlay = !overlay;
        else if (reins.press(key) || winding) continue;
        else if (key === 'KeyR') acts.push([DO.reload, ME]);
        else if (key === 'KeyG') acts.push([DO.drop, ME]);
        else if (key === 'Fire' && !tool) { firing = true; acts.push([DO.trigger, ME, 1]); }
        else if ((key === 'Fire' || key === 'KeyV') && spot && spot.hit.kind !== 'room') {
          const body = bodyOf(game, now, spot);
          touched.set(spot, poses);
          acts.push(key === 'Fire' ? grip.grab(spot, body) : grip.push(spot, body, eye));
        }
      }
      if (reset) return;

      const past = now.tick < now.head, [right, up] = hands.stride, moving = right !== 0 || up !== 0;
      // Watching what has been, only something new takes over. From then on it is the present.
      const takes = acts.some(([kind, , on]) => kind !== DO.release && !(kind === DO.trigger && !on)) || presses.some((p) => p.down && /^Key[WASDC]$/.test(p.key));
      const move = reins.move(dt, now, down, held, takes), deeds: Deed[] = [];
      if ('look' in move) { if (grip.busy) grip.release(); away = true; } else if (!past || takes) {
        if (away) { deeds.push([DO.trigger, ME, 0]); if (!grip.busy) deeds.push([DO.release]); away = false; }
        if (move.run) {
          const a = crane.ahead, crouch = +down.has('KeyC'), v = (down.has('ShiftLeft') && !grip.busy ? HURRY : WALK) * (1 - 0.45 * crouch);
          const face = goal && Math.hypot(goal[0] - chest[0], goal[2] - chest[2]) > 0.35 ? Math.atan2(goal[0] - chest[0], goal[2] - chest[2]) : heading(now, ME);
          if (goal) deeds.push([DO.aim, ME, ...goal, tool || grip.busy ? 0 : 1]);
          deeds.push([DO.walk, ME, (Math.sin(a) * up - Math.cos(a) * right) * v, (Math.cos(a) * up + Math.sin(a) * right) * v, face, crouch]);
        }
        deeds.push(...acts);
        const haul = grip.haul(eye, down.has('ShiftLeft') || down.has('ShiftRight'), hands.steering);
        if (haul) deeds.push(haul);
      } else if (acts.length) away = true;

      // The next moment is worked out while this one is drawn.
      const next = game.ask(move, deeds, overlay, nearSkin(crane.tall, canvas.clientHeight)), wanted = crane.goal;
      if (moving && riding && !self || crane.goal > CLOSE) close.clear();
      view = crane.update(dt, { aspect, room: game.room.size, pointer: [hands.x, hands.y], under: subject?.point ?? null, level: (subject?.normal[1] ?? 1) > 0.7, self: chest, walking: moving && !past, ride: close.spot(poses)?.point ?? null, centre: self, turning: hands.turning });
      if (wanted < lens && wanted < CLOSE && subject) {
        if (subject.hit.kind === 'room') close.clear(); else close.set(subject, poses);
        // On the way to his gun the pointer led his aim to the floor beside him.
        const before = meant.spot(poses);
        if (!self && before && mine(subject, poses)) aim.set(before, poses);
        from = last;
      }
      lens = crane.goal;
      if (handled && !grip.busy && off(seen(view, handled.point, aspect)) > LINGERS) touched.clear();
      const distance = now.frame.people.map((_, i) => (i === ME ? Infinity : crane.tall * Math.min(...AT.map((k) => off(seen(view, bone(now, i, k), aspect))))));
      if (!(distance[pointed]! < OFF)) pointed = distance.findIndex((d) => d < NEAR && d === Math.min(...distance));
      now.frame.people.forEach((p, i) => { if ((p.wounds?.length ?? 0) > (drawn.frame.people[i]?.wounds?.length ?? 0)) struck = i; });
      const options: RenderOptions = { keep: [riding?.point, handled?.point].filter((p) => p !== undefined), watch: [...new Set([ME, pointed, struck])].filter((i) => i >= 0), overlay: now.overlay, detail: DETAIL, dt };
      canvas.style.cursor = grip.holding ? 'grabbing' : tool ? 'grab' : 'crosshair';
      const begun = performance.now();
      renderer.render(now.frame, view, options);
      diary?.note(now.frame, begun, now.cost);
      window.seen?.({ tick: now.tick, head: now.head, aim: goal, under: spot, view, yaw: crane.yaw, tall: crane.tall, at: crane.at, cost: now.cost, rate: reins.rate, held: reins.held, holding: grip.holding, chest, light: now.frame.light.length, paused: now.frame.paused, drawn: now.overlay ? (now.overlay.lines!.length + now.overlay.arrows!.length + now.overlay.arcs!.length) / 7 : 0, close: close.spot(poses), watch: options.watch }, canvas, now.frame);
      s?.frame(now.frame, view, now.tick < drawn.tick ? 0 : reins.rate);
      drawn = now;
      if (asked - answered < ANSWERS) {
        const n = ++asked;
        void renderer.pickLater(hands.x * canvas.clientWidth, hands.y * canvas.clientHeight).then((p) => { if (n > answered) { answered = n; find(p, poses); } }, () => (answered = Math.max(answered, n)));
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

/** The body a spot lies on. 0 lets the simulation take the loose thing nearest to it: a case, a gun, a shard. */
function bodyOf(game: Game, now: Moment, { hit }: Spot): number {
  return (hit.kind === 'prop' ? now.ids[hit.index] : hit.kind === 'person' ? game.segments[hit.index]?.[hit.segment] : 0) ?? 0;
}
/** Himself, or the gun in his hands. */
function mine({ hit, point }: Pick<Spot, 'hit'> & { point: Vec3 }, at: Poses): boolean {
  if (hit.kind === 'person') return hit.index === ME;
  const b = at.people[ME]!.bones;
  return (hit.kind === 'gun' || hit.kind === 'round') && HANDS.some((h) => length(sub(point, [b[h * 7]!, b[h * 7 + 1]!, b[h * 7 + 2]!])) < 0.24);
}
/** The slide of the gun in his hands. */
function ownGun(at: Poses): Spot | null {
  for (const [index, g] of at.guns.entries()) {
    const spot: Spot = { hit: { kind: 'gun', index, part: 1 }, point: [g[7]!, g[8]!, g[9]!], normal: [0, 1, 0] };
    if (g.length > 14 && mine(spot, at)) return spot;
  }
  return null;
}
/** He is seen over his shoulder, with what he aims at behind his gun. */
function inSights(gun: Spot, aim: Spot | null, eye: Sight): boolean { return aim !== null && dot(unit(sub(aim.point, gun.point)), eye.way) > 0.8; }
function bone(now: Moment, person: number, seg: number): Vec3 { const b = now.frame.people[person]!.bones, i = seg * 7; return [b[i]!, b[i + 1]!, b[i + 2]!]; }
function heading(now: Moment, person: number): number {
  const b = now.frame.people[person]!.bones, [x, y, z, w] = [b[3]!, b[4]!, b[5]!, b[6]!];
  return Math.atan2(2 * (x * z + w * y), 1 - 2 * (x * x + y * y));
}
