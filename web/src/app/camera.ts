import type { CameraState, Vec3 } from '../render/frame';
import { add, clamp, dot, smooth, sub, type V3 } from './space';

const FOV = (13 * Math.PI) / 180, HALF = Math.tan(FOV / 2);
/** Height of what the picture shows at the pivot, metres, with the ejection port filling it. How far out it goes depends on the side: there the whole room is in view. */
export const NEAREST = 0.09;
/** Share of half the picture that he may walk away from its middle before the picture comes along, across and up; the second pair is for a thing looked at closely. */
const LOOSE = [0.52, 0.42] as const, TIGHT = [0.3, 0.3] as const;
/** And this much further while he only stands there, so that the picture does not sway with him. */
const SWAY = 0.06;
/** The picture slides this far, in halves of its size, while the pointer is at its edge. It keeps still while the pointer is nearer the middle than `EDGE`. */
const SLIDE = 0.34, EDGE = 0.6;
/** Nearer than this, the picture belongs to what was zoomed in on and not to the shooter. */
export const CLOSE = 2.4;
/** Nearer than this, the view turns about him when he is in it, and not about its own middle. */
const HIS = 5;
/** Height of the lens over the floor at least, m. */
const LOWEST = 0.03;
/** Metres that one point of the screen may show for the way skin gives to be seen: it moves by one to four millimetres. */
const SKIN = 0.0015;
/** Whether the skin of a hand is worth laying point by point, in a picture that shows `tall` metres in `points` of the screen. */
export const nearSkin = (tall: number, points: number): boolean => tall < SKIN * points;
/** Everybody in the room, seen like a stage from a corner. */
const HOME = { at: [-0.2, 1, 0.2], yaw: -0.3, tilt: 0.6, tall: 7 } as const;

/** What the crane needs to know about the scene for one picture. */
export interface Stage {
  /** Width by height of the picture. */
  aspect: number;
  room: Vec3;
  /** The pointer, as a share of the picture from the top left. */
  pointer: readonly [number, number];
  /** What the pointer is on, and whether that lies level like a floor. */
  under: Vec3 | null; level: boolean;
  /** The player's own shooter, and whether he is being walked. */
  self: Vec3; walking: boolean;
  /** The moving thing that was zoomed in on, and whether the picture brings it to its middle or leaves it where it was put. */
  ride: Vec3 | null; centre: boolean;
  /** The view is being turned by hand. */
  turning: boolean;
}
interface Axes { right: V3; up: V3; ahead: V3 }
/** The height that shows the whole room, and how far the room reaches from its middle, across and up. */
interface Widest { tall: number; middle: V3; reach: [number, number] }

/** A long lens on a crane. It looks at a point, from any side, at any height above the floor. */
export class Crane {
  yaw = 0;
  tilt = 0;
  tall = 1;
  at: V3 = [0, 0, 0];
  /** What was asked for since the last picture. */
  private turned: [number, number] = [0, 0];
  private panned: [number, number] = [0, 0];
  private want = 1;
  /** Where the picture's middle would be without the slide at its edge, and that slide. */
  private base: V3 = [0, 0, 0];
  private slid: [number, number] = [0, 0];
  /** How far the followed thing is let away from the middle: as far as the player has put it. */
  private slack: [number, number] = [9, 9];
  private whole = false;
  /** How far the picture is let past the ends of the room, so that what was zoomed in on there stays under the pointer. */
  private over: [number, number] = [0, 0];
  /** What was zoomed in on last. The view turns about it. */
  private hub: V3 | null = null;
  private focus = 1;

  constructor() { this.home(); }

  orbit(dx: number, dy: number): void { this.turned[0] -= dx; this.turned[1] += dy; }
  /** In heights of the picture. What was under the pointer stays under it. */
  pan(dx: number, dy: number): void { this.panned[0] += dx; this.panned[1] += dy; }
  zoom(by: number): void {
    this.want = Math.max(NEAREST, Math.min(this.want, this.tall * 1.6) * Math.exp(by));
    this.whole &&= by > 0;
  }

  /** Heading of "up the screen" on the floor. */
  get ahead(): number { return this.yaw + Math.PI; }
  /** How close it is going to be. */
  get goal(): number { return this.want; }

  home(): void { this.set(HOME); }

  set(pose: { at: Vec3; yaw: number; tilt: number; tall: number }): void {
    Object.assign(this, { yaw: pose.yaw, tilt: pose.tilt, tall: pose.tall, want: pose.tall, at: [...pose.at], base: [...pose.at], slid: [0, 0], slack: [9, 9], over: [0, 0], hub: null, whole: false });
  }

  /** `dt` is real time: the crane does not slow down with the world. */
  update(dt: number, s: Stage): CameraState {
    const ease = (rate: number) => 1 - Math.exp(-dt * rate);
    const walks = s.walking && !s.ride, handled = this.turned.some(Boolean) && !walks || this.panned.some(Boolean) || this.want !== this.tall && !s.centre;

    if (walks) this.hub = null;
    this.turn(s);
    if (this.panned.some(Boolean)) {
      // Along the floor or up a wall, whichever it lies on: a move straight across the picture would lead through them.
      const { right } = this.axes, [way, slant]: [V3, number] = s.level ? [[-Math.sin(this.yaw), 0, -Math.cos(this.yaw)], Math.sin(this.tilt)] : [[0, 1, 0], Math.cos(this.tilt)];
      this.base = add(add(this.base, right, -this.panned[0] * this.tall), way, this.panned[1] * this.tall / Math.max(slant, 0.25));
      this.hub = null;
      this.panned = [0, 0];
    }
    const widest = this.widest(s);
    if (this.whole || this.want >= widest.tall) { this.want = widest.tall; this.whole = true; }
    // Whoever walks wants to see where he goes.
    if (walks) this.want = Math.max(this.want, CLOSE);
    this.near(ease(16), s, widest);
    this.follow(ease, s, handled);
    this.base = this.inside(this.base, widest, s.aspect);

    const slide: [number, number] = s.centre ? [0, 0] : [edge(2 * s.pointer[0] - 1), edge(1 - 2 * s.pointer[1])], was = this.slid, k = ease(11);
    this.slid = s.turning ? slide : [settle(was[0], slide[0], k), settle(was[1], slide[1], k)];
    // The pointer moves while it turns the view, and that must not slide the picture.
    if (s.turning) this.base = add(this.base, this.off([was[0] - slide[0], was[1] - slide[1]], s.aspect));
    this.at = this.inside(add(this.base, this.off(this.slid, s.aspect)), widest, s.aspect);
    // The lens stays above the floor.
    this.tilt = Math.max(this.tilt, Math.asin(clamp((LOWEST - this.at[1]) / this.reach, 0, 1)));
    return this.sharpen(s, ease(7));
  }

  /** Turns the view about what is looked at, which stays where it is in the picture. */
  private turn(s: Stage): void {
    if (!this.turned.some(Boolean)) return;
    const was = this.axes, about = s.ride ?? this.hub ?? (this.tall < HIS && this.shows(s.self, s.aspect) ? s.self : this.base), d = sub(this.base, about);
    this.yaw += this.turned[0];
    this.tilt = clamp(this.tilt + this.turned[1], 0.03, 1.45);
    this.turned = [0, 0];
    const { right, up, ahead } = this.axes;
    this.base = add(add(add(about, right, dot(d, was.right)), up, dot(d, was.up)), ahead, dot(d, was.ahead));
  }

  /** Goes nearer or further along the line to what is under the pointer, so that it stays there. */
  private near(k: number, s: Stage, widest: Widest): void {
    if (this.whole) this.over = [settle(this.over[0], 0, k), settle(this.over[1], 0, k)];
    if (this.tall === this.want) return;
    const goal = Math.log(this.want), log = settle(Math.log(this.tall), goal, k), tall = log === goal ? this.want : Math.exp(log), by = tall / this.tall;
    const about = s.under ?? this.at, at = this.inside(add(this.base, this.off(this.slid, s.aspect)), widest, s.aspect);
    const { ahead } = this.axes, d = sub(at, about), deep = dot(d, ahead), far = this.reach;
    this.tall = tall;
    // On the way out, what lay a little nearer or further than the middle must not end up tens of metres from it.
    const deeper = deep * Math.min(1, by), wider = (this.reach - deeper) / Math.max(far - deep, 0.2 * far);
    this.base = add(add(add(add(about, d, wider), ahead, -deep * wider), ahead, deeper), this.off(this.slid, s.aspect), -1);
    if (by < 1) {
      this.hub = tall < CLOSE ? [...about] : null;
      const past = [this.base, add(this.base, this.off(this.slid, s.aspect))].map((p) => this.beyond(p, widest, s.aspect));
      this.over = [Math.max(past[0]![0], past[1]![0]), Math.max(past[0]![1], past[1]![1])];
    } else if (tall >= CLOSE) this.hub = null;
  }

  /** Keeps up with a thing that moves, once it is well away from the middle. Where the player puts it in the picture, it stays. */
  private follow(ease: (rate: number) => number, s: Stage, handled: boolean): void {
    if (!s.ride && this.want < CLOSE) return;
    const { right, up, ahead } = this.axes, d = sub(s.ride ?? s.self, this.base), half = [this.tall * s.aspect / 2, this.tall / 2] as const, box = s.ride ? TIGHT : LOOSE, k = ease(s.ride ? 9 : 5), more = s.ride || s.walking ? 0 : SWAY;
    [dot(d, right), dot(d, up)].forEach((x, i) => {
      const a = Math.abs(x) / half[i]!, back = this.slack[i]! - (s.centre ? ease(5) : s.walking && !s.ride ? ease(3) : 0) * (this.slack[i]! - box[i]!);
      this.slack[i] = Math.max(box[i]!, handled ? a + more : Math.min(back, a + more));
      if (a > this.slack[i]!) this.base = add(this.base, i ? up : right, Math.sign(x) * (a - this.slack[i]!) * half[i]! * k);
    });
    // The view turns about a point at its depth, so that it does not swing out of the picture.
    if (s.ride || s.walking) this.base = add(this.base, ahead, dot(d, ahead) * (s.ride ? k : ease(2)));
  }

  private widest({ aspect, room }: Stage): Widest {
    const { right, up, ahead } = this.axes, seen: V3[] = [];
    for (const x of [-0.5, 0.5]) for (const z of [-0.5, 0.5]) {
      // A wall between the room and the lens is cut away.
      const stands = smooth(Math.max(Math.sign(x) * ahead[0], Math.sign(z) * ahead[2]), -0.05, 0.15);
      for (const y of [0, room[1] * stands]) { const p: V3 = [x * room[0], y, z * room[2]]; seen.push([dot(p, right), dot(p, up), dot(p, ahead)]); }
    }
    const span = (i: 0 | 1 | 2) => [Math.min(...seen.map((p) => p[i])), Math.max(...seen.map((p) => p[i]))] as const, [x0, x1] = span(0), [y0, y1] = span(1), x = (x0 + x1) / 2, y = (y0 + y1) / 2;
    const tall = Math.max(...seen.map((p) => 2 * (Math.max(Math.abs(p[0] - x) / aspect, Math.abs(p[1] - y)) / 0.97 - p[2] * HALF)));
    return { tall, middle: add(add([0, 0, 0], right, x), up, y), reach: [(x1 - x0) / 2, (y1 - y0) / 2] };
  }

  /** How far the picture's middle may be from the room's, across and up, without looking past the ends of the room. */
  private play(w: Widest, aspect: number): [number, number] { return [Math.max(0, w.reach[0] - this.tall * aspect / 2), Math.max(0, w.reach[1] - this.tall / 2)]; }

  private beyond(p: V3, w: Widest, aspect: number): [number, number] {
    const { right, up } = this.axes, d = sub(p, w.middle), [x, y] = this.play(w, aspect);
    return [Math.max(0, Math.abs(dot(d, right)) - x), Math.max(0, Math.abs(dot(d, up)) - y)];
  }

  private inside(p: V3, w: Widest, aspect: number): V3 {
    const { right, up } = this.axes, d = sub(p, w.middle), play = this.play(w, aspect);
    return [right, up].reduce((q, a, i) => { const v = dot(d, a), most = play[i]! + this.over[i]!; return add(q, a, clamp(v, -most, most) - v); }, p);
  }

  private shows(p: Vec3, aspect: number): boolean {
    const { right, up } = this.axes, d = sub(p, this.base);
    return Math.abs(dot(d, right)) < this.tall * aspect / 2 && Math.abs(dot(d, up)) < this.tall / 2;
  }

  private off([x, y]: readonly [number, number], aspect: number): V3 {
    const { right, up } = this.axes;
    return add(add([0, 0, 0], right, x * this.tall * aspect / 2), up, y * this.tall / 2);
  }

  private get axes(): Axes {
    const [s, c, sy, cy] = [Math.sin(this.tilt), Math.cos(this.tilt), Math.sin(this.yaw), Math.cos(this.yaw)];
    return { right: [cy, 0, -sy], up: [-s * sy, c, -s * cy], ahead: [-c * sy, -s, -c * cy] };
  }

  private get reach(): number { return this.tall / (2 * HALF); }

  state(): CameraState {
    const [x, y, z] = this.at, { ahead } = this.axes;
    return { position: add(this.at, ahead, -this.reach), target: [x, y, z], fovY: FOV, fStop: this.lens() };
  }

  /** Close up, the lens is focused on what is looked at. */
  private sharpen(s: Stage, k: number): CameraState {
    const v = this.state(), on = this.tall < 3 ? s.under ?? s.ride ?? this.at : this.at;
    const deep = (p: Vec3) => dot(sub(p, v.position), this.axes.ahead) / this.reach, mid = s.ride ? deep(s.ride) : 1;
    this.focus = settle(this.focus, clamp(deep(on), 0.75 * mid, 1.25 * mid), k);
    return { ...v, focus: this.focus * this.reach };
  }

  /** Close in, a real lens would leave almost nothing sharp, so the iris closes as it nears. */
  private lens(): number { return Math.min(32, 5.6 + 2.2 / this.tall); }
}

/** Part of the way to a goal, and all of it at the end, so that a picture at rest is at rest. */
const settle = (x: number, goal: number, k: number): number => (Math.abs(goal - x) < 2e-4 ? goal : x + (goal - x) * k);
const edge = (x: number): number => Math.sign(x) * SLIDE * smooth(Math.abs(x), EDGE, 1);
