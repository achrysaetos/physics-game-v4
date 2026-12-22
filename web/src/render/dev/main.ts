import { createRenderer, type CameraState, type DebugView, type FrameInput, type RenderOptions } from '../index';
import { mockFrame, views } from './mock';

declare global { interface Window { __shots?: { name: string; png: string }[] } }

const q = new URLSearchParams(location.search);
const num = (k: string, d: number) => (q.has(k) ? Number(q.get(k)) : d);
const canvas = document.querySelector<HTMLCanvasElement>('#view')!;
const renderer = createRenderer(canvas, './assets/');
const w = innerWidth, h = innerHeight;
renderer.resize(w, h, num('scale', 1));

const options: RenderOptions = { ev: num('ev', 9.5), ...(q.has('debug') ? { debug: q.get('debug') as DebugView } : {}) };
const camera = (name: string): CameraState => views[name] ?? views.wide!;

if (q.has('live')) {
  let t = 0;
  const loop = () => { t += 1 / 60; renderer.render(mockFrame(t, 1 / 60), camera(q.get('view') ?? 'wide'), options); requestAnimationFrame(loop); };
  loop();
} else {
  const names = (q.get('view') ?? 'wide').split(',');
  const t = num('t', 2), samples = num('samples', 8);
  const frame: FrameInput = mockFrame(t, 1 / 60);
  renderer.render(frame, camera(names[0]!), options);
  await renderer.readyPromise;
  const shots: { name: string; png: string }[] = [];
  for (const name of names) {
    const t0 = performance.now();
    renderer.capture(frame, camera(name), { ...options, samples });
    shots.push({ name, png: canvas.toDataURL('image/png') });
    console.log(`${name}: ${((performance.now() - t0) / samples).toFixed(0)} ms a sample, ${renderer.three.info.render.calls} calls, ${renderer.three.info.render.triangles} triangles`);
  }
  window.__shots = shots;
}
