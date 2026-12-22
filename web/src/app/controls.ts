import type { Crane } from './camera';

/** A key or button going down or up. The left button is called Fire. */
export interface Press { key: string; down: boolean }

const TAKEN = new Set(['Space', 'Tab', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Backspace', 'Quote', 'Slash']);
/** Real milliseconds after the last movement of two fingers during which the view still counts as being turned. */
const COASTING = 160;
/** Bits of `buttons` of a pointer event. */
const LEFT = 1, RIGHT = 2, MIDDLE = 4;
/** Safari tells a click of a mouse wheel in multiples of this, and a trackpad in whole numbers. */
const CLICK = 4.000244140625;

/**
 * What the hands are doing. Mouse: left fires, right drag turns the view, middle drag moves it, the wheel zooms.
 * Trackpad: two fingers turn and tilt, a pinch zooms. With Shift, what turns the view moves it instead.
 */
export class Controls {
  /** Everything held down. */
  readonly down = new Set<string>();
  /** The pointer, as a share of the picture's width and height. */
  x = 0.5; y = 0.5;
  /** While the list of keys is up, they do nothing. */
  idle = false;
  private presses: Press[] = [];
  private buttons = 0;
  private drag: { from: [number, number]; pan: boolean } | null = null;
  private coasting = -Infinity;
  /** The pointer has moved or clicked since two fingers last began to turn the view, whose glide may still go on. */
  private pointing = true;
  private pinch = 1;

  constructor(private readonly canvas: HTMLCanvasElement, private readonly crane: Crane) {
    canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    canvas.addEventListener('pointerdown', (e) => {
      canvas.setPointerCapture(e.pointerId);
      this.point(e);
      this.held(e);
    });
    canvas.addEventListener('pointermove', (e) => {
      this.point(e);
      this.held(e);
      if (!this.drag) { this.pointing = true; return; }
      const [x, y] = this.drag.from;
      this.steer(e.clientX - x, e.clientY - y, this.drag.pan, 1);
      this.drag.from = [e.clientX, e.clientY];
    });
    canvas.addEventListener('pointerup', (e) => this.held(e));
    canvas.addEventListener('pointercancel', () => this.letGo());
    canvas.addEventListener('wheel', (e) => { e.preventDefault(); this.wheel(e); }, { passive: false });
    // Safari tells of a pinch in its own way.
    for (const type of ['gesturestart', 'gesturechange', 'gestureend']) {
      addEventListener(type, (e) => {
        e.preventDefault();
        const { scale } = e as Event & { scale: number };
        if (type === 'gesturechange') this.crane.zoom(-Math.log(scale / this.pinch));
        this.pinch = type === 'gesturechange' ? scale : 1;
      }, { passive: false });
    }
    addEventListener('keydown', (e) => {
      // While Cmd is down a Mac does not say when other keys come up.
      if (e.metaKey) return this.letGo();
      if (e.ctrlKey) return;
      if (TAKEN.has(e.code)) e.preventDefault();
      if (!e.repeat) this.press(e.code);
    });
    addEventListener('keyup', (e) => this.lift(e.code));
    addEventListener('blur', () => this.letGo());
  }

  /** The view is being turned or moved by hand. */
  get turning(): boolean { return this.drag !== null || performance.now() - this.coasting < COASTING; }
  /** And the pointer means nothing by where it is. */
  get steering(): boolean { return this.turning && !(this.drag === null && this.pointing); }

  /** While one button is down, others going down or up are told as movements. */
  private held(e: PointerEvent): void {
    const changed = e.buttons ^ this.buttons;
    this.buttons = e.buttons;
    if (changed & LEFT) { if (e.buttons & LEFT) this.press('Fire'); else this.lift('Fire'); }
    if (!(e.buttons & (RIGHT | MIDDLE))) this.drag = null; else this.drag ??= { from: [e.clientX, e.clientY], pan: (e.buttons & MIDDLE) !== 0 || e.shiftKey };
  }

  private press(key: string): void {
    if (this.idle && key !== 'KeyH' && key !== 'Escape') return;
    this.pointing = true;
    this.down.add(key);
    this.presses.push({ key, down: true });
  }

  private lift(key: string): void { if (this.down.delete(key)) this.presses.push({ key, down: false }); }

  private letGo(): void {
    for (const key of [...this.down]) this.lift(key);
    this.drag = null;
  }

  private point(e: PointerEvent): void {
    const r = this.canvas.getBoundingClientRect();
    this.x = (e.clientX - r.left) / r.width;
    this.y = (e.clientY - r.top) / r.height;
  }

  private steer(dx: number, dy: number, pan: boolean, speed: number): void {
    if (this.idle) return;
    if (pan) this.crane.pan(dx / this.canvas.clientHeight, dy / this.canvas.clientHeight); else this.crane.orbit(dx * 0.0055 * speed, dy * 0.0045 * speed);
  }

  private wheel(e: WheelEvent): void {
    if (this.idle) return;
    // Browsers report a pinch as a wheel with Ctrl held.
    if (e.ctrlKey) return this.crane.zoom(e.deltaY * 0.012);
    const turns = notches(e);
    if (turns) return this.crane.zoom(turns * 0.16);
    const now = performance.now();
    if (now - this.coasting > COASTING) this.pointing = false;
    this.coasting = now;
    this.steer(-e.deltaX, -e.deltaY, e.shiftKey, 0.7);
  }

  /** Walking direction on the screen: right and up, at most 1 long. */
  get stride(): [number, number] {
    const on = (key: string) => (this.down.has(key) ? 1 : 0), r = on('KeyD') - on('KeyA'), u = on('KeyW') - on('KeyS'), n = Math.hypot(r, u) || 1;
    return [r / n, u / n];
  }

  /** Everything pressed and let go since the last picture, in order. */
  take(): Press[] { const p = this.presses; this.presses = []; return p; }
}

/** Clicks of a mouse wheel, or 0 for two fingers on a trackpad, for which browsers give old and new units three to one. */
function notches(e: WheelEvent): number {
  const old = Math.abs((e as WheelEvent & { wheelDeltaY?: number }).wheelDeltaY ?? 0), y = Math.abs(e.deltaY), way = Math.sign(e.deltaY);
  if (e.deltaMode !== 0) return way;
  const clicks = y / CLICK;
  if (old && !Number.isInteger(y) && Math.abs(clicks - Math.round(clicks)) < 1e-3) return way * Math.min(3, clicks);
  if (e.deltaX !== 0 || Math.abs(old - 3 * y) < 1) return 0;
  return old ? way * Math.min(3, Math.max(0.25, old / 120)) : y >= 100 && Number.isInteger(y) ? way : 0;
}
