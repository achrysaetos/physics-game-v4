import type { Crane } from './camera';

/** Simulated seconds per second, from real time down to a hundredth. */
export const SPEEDS = [1, 0.5, 0.25, 0.1, 0.05, 0.02, 0.01] as const;

/**
 * What the hands are doing. Mouse: left fires, right drag turns the view, wheel zooms, middle drag turns too.
 * Trackpad: two fingers turn and tilt, a pinch zooms.
 */
export class Controls {
  readonly down = new Set<string>();
  /** Keys and clicks since the last picture. */
  pressed: string[] = [];
  x = 0.5; y = 0.5;
  fire = false;
  /** While the list of keys is up, they do nothing. */
  idle = false;
  private turning = false;

  constructor(private readonly canvas: HTMLCanvasElement, private readonly crane: Crane) {
    canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    canvas.addEventListener('pointerdown', (e) => {
      canvas.setPointerCapture(e.pointerId);
      this.point(e);
      if (e.button === 0) { this.fire = true; this.pressed.push('Fire'); } else this.turning = true;
    });
    canvas.addEventListener('pointermove', (e) => {
      this.point(e);
      if (this.turning) crane.orbit(e.movementX * 0.0055, e.movementY * 0.0045);
    });
    const up = (e: PointerEvent) => { if (e.button === 0) { this.fire = false; this.pressed.push('Release'); } else this.turning = false; };
    canvas.addEventListener('pointerup', up);
    canvas.addEventListener('pointercancel', () => { this.fire = this.turning = false; });
    canvas.addEventListener('wheel', (e) => { e.preventDefault(); this.wheel(e); }, { passive: false });
    addEventListener('keydown', (e) => {
      if (this.idle) return;
      if (e.metaKey || e.ctrlKey && e.code !== 'ControlLeft') return;
      if (['Space', 'Tab', 'ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Backspace', 'Quote', 'Slash'].includes(e.code)) e.preventDefault();
      if (!e.repeat) this.pressed.push(e.code);
      this.down.add(e.code);
    });
    addEventListener('keyup', (e) => this.down.delete(e.code));
    addEventListener('blur', () => { this.down.clear(); this.fire = this.turning = false; });
  }

  private point(e: PointerEvent): void {
    const r = this.canvas.getBoundingClientRect();
    this.x = (e.clientX - r.left) / r.width;
    this.y = (e.clientY - r.top) / r.height;
  }

  private wheel(e: WheelEvent): void {
    // Browsers report a pinch as a wheel with Ctrl held.
    if (e.ctrlKey) return this.crane.zoom(e.deltaY * 0.012);
    const notched = e.deltaMode !== 0 || (e.deltaX === 0 && Math.abs(e.deltaY) >= 100 && Number.isInteger(e.deltaY));
    if (notched) this.crane.zoom(Math.sign(e.deltaY) * 0.16); else this.crane.orbit(e.deltaX * 0.004, e.deltaY * 0.003);
  }

  /** Walking direction on the screen: right and up, at most 1 long. */
  get stride(): [number, number] {
    const on = (...keys: string[]) => (keys.some((k) => this.down.has(k)) ? 1 : 0);
    const r = on('KeyD') - on('KeyA'), u = on('KeyW') - on('KeyS'), n = Math.hypot(r, u) || 1;
    return [r / n, u / n];
  }

  take(): string[] { const p = this.pressed; this.pressed = []; return p; }
}
