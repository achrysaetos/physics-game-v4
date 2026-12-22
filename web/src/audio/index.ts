/**
 * Everything heard. The engine is `sound/` compiled to WebAssembly and runs in an AudioWorklet.
 *
 *   const sound = await createSound();
 *   sound.setRoom(room);
 *   sound.setProps(placed.props);               // body ids, in the order of room.json `props`
 *   sound.nameGunSounds(-1, pistol.sounds);     // spec/pistol.json
 *   ...each drawn frame: sound.frame(input, camera, speed);
 *
 * The browser keeps sound off until the first click or key. The engine wakes itself then.
 */
import type { CameraState, FrameInput, RoomSpec, Vec3 } from '../render/frame';
import processorSource from './processor.js?raw';

const EVENT = 16;
const PANE = 8;
const PANE_GONE = 2;

export interface SoundOptions {
  /** Another seed performs the same events differently. */
  seed?: number;
  /** 0 to 1, default 1. */
  volume?: number;
  wasmUrl?: string;
}

export interface SoundStats {
  /** Share of one core spent, from millisecond clock ticks over half a second. */
  load: number;
  voices: number;
  /** Since the start: events refused, and voices given up to stay inside the cost cap. */
  dropped: number;
}

export interface PersonBuild {
  /** `idA` of the person's breath events. */
  id: number;
  height: number;
  mass: number;
  sex: 'm' | 'f';
}

interface Command {
  call: string;
  args?: readonly number[];
  text?: Uint8Array;
  events?: Float32Array;
}
type Report = SoundStats | { error: string };

export async function createSound(options: SoundOptions = {}): Promise<Sound> {
  const context = new AudioContext({ latencyHint: 'interactive', sampleRate: 48_000 });
  const module = URL.createObjectURL(new Blob([processorSource], { type: 'text/javascript' }));
  try {
    const url = options.wasmUrl ?? new URL(`${import.meta.env.BASE_URL}assets/audio/sound.wasm`, document.baseURI).href;
    const [response] = await Promise.all([fetch(url), context.audioWorklet.addModule(module)]);
    const wasm = await response.arrayBuffer();
    if (!response.ok || !WebAssembly.validate(wasm)) throw new Error(`${url} is not the sound engine (status ${response.status})`);
    const node = new AudioWorkletNode(context, 'sound', {
      numberOfInputs: 0,
      outputChannelCount: [2],
      processorOptions: { wasm, seed: (options.seed ?? 1) >>> 0 },
    });
    return new Sound(context, node, options.volume ?? 1);
  } catch (error) {
    void context.close();
    throw error;
  } finally {
    URL.revokeObjectURL(module);
  }
}

/**
 * Where the ears are for a camera: on the line from the focus back to the camera, as far off as
 * the picture is tall there. Zooming in brings them closer although the camera stays put.
 */
export function earPosition(camera: CameraState, size: Vec3 | null): [number, number, number] {
  const back = [0, 1, 2].map((k) => camera.position[k]! - camera.target[k]!);
  const reach = Math.hypot(...back) || 1;
  const depth = camera.focus ?? reach;
  const seen = 2 * depth * Math.tan(camera.fovY / 2);
  const off = Math.min(depth, Math.max(0.35, 0.9 * seen));
  const ear = [0, 1, 2].map((k) => camera.position[k]! + (back[k]! / reach) * (off - depth)) as [number, number, number];
  if (!size) return ear;
  const pad = 0.25;
  const hold = (v: number, lo: number, hi: number) => Math.min(hi - pad, Math.max(lo + pad, v));
  return [hold(ear[0], -size[0] / 2, size[0] / 2), hold(ear[1], 0, size[1]), hold(ear[2], -size[2] / 2, size[2] / 2)];
}

export class Sound {
  stats: SoundStats = { load: 0, voices: 0, dropped: 0 };
  private size: Vec3 | null = null;
  private speed = 1;
  private time = NaN;
  private gone = new Set<number>();
  private readonly off = new AbortController();

  constructor(readonly context: AudioContext, readonly node: AudioWorkletNode, volume: number) {
    node.port.onmessage = ({ data }: MessageEvent<Report>) => {
      if ('error' in data) console.error(data.error);
      else this.stats = data;
    };
    node.onprocessorerror = (event) => console.error('The sound engine stopped after an error in its audio thread.', (event as ErrorEvent).message);
    node.connect(context.destination);
    this.setVolume(volume);

    const wake = () => {
      if (!document.hidden && context.state !== 'running') void context.resume();
    };
    const { signal } = this.off;
    for (const type of ['pointerdown', 'pointerup', 'keydown', 'touchend']) addEventListener(type, wake, { signal, capture: true, passive: true });
    document.addEventListener('visibilitychange', () => (document.hidden ? void context.suspend() : wake()), { signal });
  }

  get running(): boolean {
    return this.context.state === 'running';
  }

  setRoom(room: RoomSpec): void {
    this.size = room.size;
    const { size, solids, panes, props } = room;
    this.send({ call: 'set_room', text: new TextEncoder().encode(JSON.stringify({ size, solids, panes, props })) });
  }

  /** `bodies[i]` is the id that events use for `room.props[i]`. */
  setProps(bodies: ArrayLike<number>): void {
    for (let i = 0; i < bodies.length; i++) this.send({ call: 'set_prop', args: [bodies[i]!, i] });
  }

  /** Voices follow the build. The number of people also changes how long the room rings. */
  setPeople(people: readonly PersonBuild[]): void {
    this.send({ call: 'set_people', args: [people.length] });
    for (const p of people) this.send({ call: 'set_person', args: [p.id, p.height, p.mass, p.sex === 'f' ? 1 : 0] });
  }

  /** The `sounds` list of a gun's spec. `gun` is `idA` of its events, or -1 for every gun. */
  nameGunSounds(gun: number, sounds: readonly { id: number; name: string }[]): void {
    const encoder = new TextEncoder();
    for (const s of sounds) this.send({ call: 'set_gun_sound', args: [gun, s.id], text: encoder.encode(s.name) });
  }

  /** One call per drawn frame. `speed` is simulated seconds per second, 0 when time stands still. */
  frame(input: FrameInput, camera: CameraState, speed: number): void {
    const from = input.time - input.dt;
    if (input.time < this.time || from > this.time + 0.1) this.reset();
    this.time = input.time;
    this.setTimeScale(input.paused ? 0 : speed);
    this.listen(camera);
    for (let i = 0; i * PANE < input.panes.length; i++) {
      if (input.panes[i * PANE] === PANE_GONE && !this.gone.has(i)) this.setPane(i, true);
    }
    if (!input.paused) this.push(input.events, from, input.time);
  }

  /** Events of contract kinds, 16 floats each, polled over simulated `t0` to `t1` seconds. Copied. */
  push(events: Float32Array, t0: number, t1: number): void {
    // A sleeping audio thread would hoard these and play them all at the first click.
    if (!this.running || events.length < EVENT) return;
    const copy = events.slice();
    this.send({ call: 'push', args: [copy.length / EVENT, t0, t1], events: copy }, [copy.buffer]);
  }

  listen(camera: CameraState): void {
    if (!this.running) return;
    const { position: p, target: t } = camera;
    this.send({ call: 'set_listener', args: [...earPosition(camera, this.size), t[0] - p[0], t[1] - p[1], t[2] - p[2], 0, 1, 0] });
  }

  setPane(index: number, broken: boolean): void {
    if (broken) this.gone.add(index);
    else this.gone.delete(index);
    this.send({ call: 'set_pane', args: [index, broken ? 1 : 0] });
  }

  setTimeScale(speed: number): void {
    if (speed === this.speed) return;
    this.speed = speed;
    this.send({ call: 'set_time_scale', args: [speed] });
  }

  setVolume(volume: number): void {
    this.send({ call: 'set_volume', args: [volume] });
  }

  /** Drops everything still in the air. Call it when time jumps; `frame` does so by itself. */
  reset(): void {
    this.gone.clear();
    this.send({ call: 'reset' });
  }

  close(): void {
    this.off.abort();
    this.node.disconnect();
    void this.context.close();
  }

  private send(command: Command, move: Transferable[] = []): void {
    this.node.port.postMessage(command, move);
  }
}
