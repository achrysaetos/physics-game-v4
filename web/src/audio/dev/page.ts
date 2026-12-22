/** Drives the real engine in a real AudioContext with a made-up simulation clock, and records it. */
import materials from '../../../../spec/materials.json';
import pistol from '../../../../spec/pistol.json';
import roomJson from '../../../../spec/room.json';
import type { CameraState, FrameInput, RoomSpec } from '../../render/frame';
import { createSound } from '../index';

const room = roomJson as unknown as RoomSpec;
const mat = (id: string) => (materials as { id: string }[]).findIndex((m) => m.id === id);

const recorder = `registerProcessor('tape', class extends AudioWorkletProcessor {
  process([input]) {
    if (input[0]) this.port.postMessage([input[0].slice(), (input[1] ?? input[0]).slice()]);
    return true;
  }
});`;

/** Simulated seconds of each event, on a timeline that `run` plays, slows and rewinds. */
const script: [number, number[]][] = [
  [0.5, [4, 0, 1, 0, 0, 0, -4, 1.45, 0.1, 1, 0, 0, 0, 36e6, 0.4e-3, 365]],
  [0.5095, [5, 0, 1, 0, 0, 0, -4.2, 1.45, 0.1, 0, 0, 0, 0, 1.7, 3.6, 10]],
  [0.95, [1, 0, 300, 0, mat('brass'), mat('concrete'), -4, 0, 0.6, 0, 1, 0, 0.02, 4.2, 0.004, 0.005]],
  [1.55, [6, 0, 0, 0, mat('concrete'), mat('concrete'), 5.9, 1.2, 0.3, -1, 0, 0, 480, 350, 0, 0]],
];

interface Result { left: number[]; right: number[]; rate: number; before: string; after: string; stats: unknown }
declare global {
  interface Window { __listen?: () => Promise<Result>; __ready?: boolean }
}

const sound = await createSound({ seed: 3 });
sound.setRoom(room);
sound.setProps(room.props.map((_, i) => i + 1));
sound.setPeople([{ id: 0, height: 1.8, mass: 82, sex: 'm' }, { id: 1, height: 1.72, mass: 70, sex: 'f' }]);
sound.nameGunSounds(-1, pistol.sounds);
const before = sound.context.state;
const state = document.getElementById('state')!;
state.textContent = `Audio is ${before}. Click.`;

const camera: CameraState = { position: [-1.5, 1.7, 1.6], target: [-4, 1.4, 0.1], fovY: 0.9 };
const none = new Float32Array(0);
const empty = { dt: 0, world: null, bodies: none, people: [], guns: [], rounds: none, bullets: none, shards: none, marks: none, grains: none, light: none, clouds: none, glow: none, air: null };

window.__listen = async () => {
  const url = URL.createObjectURL(new Blob([recorder], { type: 'text/javascript' }));
  await sound.context.audioWorklet.addModule(url);
  const tape = new AudioWorkletNode(sound.context, 'tape', { numberOfOutputs: 0 });
  const chunks: [Float32Array, Float32Array][] = [];
  tape.port.onmessage = (e) => chunks.push(e.data);
  sound.node.connect(tape);
  const start = performance.now();
  let time = 0;
  let last = start;
  let rewound = false;
  const panes = new Float32Array(room.panes.length * 8);
  await new Promise<void>((done) => {
    const step = () => {
      const now = performance.now();
      const heard = (now - start) / 1000;
      if (heard > 6) return done();
      const speed = heard > 1.5 && heard < 3.5 ? 0.1 : 1;
      if (heard > 4 && !rewound) {
        rewound = true;
        time = 0.4;
      }
      const dt = Math.min(0.1, (now - last) / 1000) * speed;
      last = now;
      const from = time;
      time += dt;
      const due = script.filter(([t]) => t >= from && t < time).map(([t, e]) => e.map((x, i) => (i === 1 ? t - from : x)));
      sound.frame({ ...empty, time, dt, events: new Float32Array(due.flat()), panes } as unknown as FrameInput, camera, speed);
      state.textContent = `t ${time.toFixed(2)} s, ${JSON.stringify(sound.stats)}`;
      requestAnimationFrame(step);
    };
    step();
  });
  const join = (c: 0 | 1) => chunks.flatMap((x) => Array.from(x[c]));
  return { left: join(0), right: join(1), rate: sound.context.sampleRate, before, after: sound.context.state, stats: sound.stats };
};
window.__ready = true;
