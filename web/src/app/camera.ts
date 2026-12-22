import type { CameraState, Vec3 } from '../render/frame';

const FOV = (13 * Math.PI) / 180;
/** Height of what the picture shows at the focus, metres: the ejection port to the whole shop. */
export const NEAREST = 0.09, WIDEST = 7.6;

/** A long lens on a crane: it looks at a point, from any side, at any height above the floor. */
export class Crane {
  yaw = -0.72;
  tilt = 0.62;
  tall = 4.6;
  at: [number, number, number] = [-1.5, 1.0, 0.2];
  private want = { yaw: this.yaw, tilt: this.tilt, tall: this.tall };
  private focus = 1;

  orbit(dx: number, dy: number): void {
    this.want.yaw -= dx;
    this.want.tilt = Math.min(1.45, Math.max(0.03, this.want.tilt + dy));
  }

  zoom(by: number): void { this.want.tall = Math.min(WIDEST, Math.max(NEAREST, this.want.tall * Math.exp(by))); }

  /** Heading of "up the screen" on the floor. */
  get ahead(): number { return this.yaw + Math.PI; }

  set(pose: { at: Vec3; yaw: number; tilt: number; tall: number }): void {
    Object.assign(this, { yaw: pose.yaw, tilt: pose.tilt, tall: pose.tall, at: [...pose.at] });
    this.want = { yaw: pose.yaw, tilt: pose.tilt, tall: pose.tall };
  }

  /** `at` is what to keep in the middle, `sharp` a point that should be in focus. `dt` is real time: the crane does not slow down with the world. */
  update(dt: number, at: Vec3, sharp: Vec3 | null): CameraState {
    const ease = (rate: number) => 1 - Math.exp(-dt * rate);
    this.yaw += (this.want.yaw - this.yaw) * ease(18);
    this.tilt += (this.want.tilt - this.tilt) * ease(18);
    this.tall += (this.want.tall - this.tall) * ease(12);
    for (let k = 0; k < 3; k++) this.at[k]! += (at[k]! - this.at[k]!) * ease(5);
    const s = this.state();
    if (sharp) {
      const d = [0, 1, 2].map((k) => s.target[k]! - s.position[k]!), n = Math.hypot(...d);
      const along = [0, 1, 2].reduce((a, k) => a + (sharp[k]! - s.position[k]!) * (d[k]! / n), 0) / n;
      this.focus += (Math.min(1.3, Math.max(0.7, along)) - this.focus) * ease(6);
    }
    return { ...s, focus: this.focus * this.reach };
  }

  private get reach(): number { return this.tall / (2 * Math.tan(FOV / 2)); }

  state(): CameraState {
    const r = this.reach, c = Math.cos(this.tilt), [x, y, z] = this.at;
    return { position: [x + r * c * Math.sin(this.yaw), y + r * Math.sin(this.tilt), z + r * c * Math.cos(this.yaw)], target: [x, y, z], fovY: FOV, fStop: this.lens() };
  }

  /** Close in, a real lens would leave almost nothing sharp, so the iris closes as it nears. */
  private lens(): number { return Math.min(32, 5.6 + 2.2 / this.tall); }
}
