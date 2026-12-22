import { createRenderer, type CameraState, type DebugView, type FrameInput, type RenderOptions, type ScarView, type ShardDef } from '../index';
import { fixture, mockFrame, mockOverlay, scene, views, world } from './mock';

declare global { interface Window { __shots?: { name: string; png: string }[] } }

const q = new URLSearchParams(location.search);
const num = (k: string, d: number) => (q.has(k) ? Number(q.get(k)) : d);
const canvas = document.querySelector<HTMLCanvasElement>('#view')!;
const renderer = createRenderer(canvas, './assets/');
for (const s of (q.get('scene') ?? '').split(',')) scene.add(s);
const w = innerWidth, h = innerHeight;
renderer.resize(w, h, num('scale', 1));

const options: RenderOptions = { ev: num('ev', 9.5), ...(q.has('debug') ? { debug: q.get('debug') as DebugView } : {}) };
const camera = (name: string): CameraState => views[name] ?? views.wide!;

/** Reads what `tools/damage` wrote: every array in the JSON is [byte offset, length] in the .bin beside it. */
async function load<T>(name: string): Promise<T[]> {
  const at = `/@fs/tmp/render/fixture/${name}`, [list, bin] = await Promise.all([fetch(`${at}.json`).then((r) => r.json()), fetch(`${at}.bin`).then((r) => r.arrayBuffer())]);
  const read = (v: unknown, k: string): unknown => (Array.isArray(v) && k !== 'pose' ? new (k === 'index' ? Uint32Array : Float32Array)(bin, v[0], v[1])
    : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([key, x]) => [key, read(x, key)])) : v);
  return (list as unknown[]).map((x) => read(x, '') as T);
}
if (scene.has('scars')) fixture.scars = await load<ScarView>('scars');
if (scene.has('ruin')) {
  const defs = await load<ShardDef & { pose: number[] }>('glass'), first = world.shardDefs.length;
  (world.shardDefs as ShardDef[]).push(...defs);
  fixture.glass = new Float32Array(defs.flatMap((d, i) => [first + i, ...d.pose]));
}

if (q.has('live')) {
  let t = 0;
  const loop = () => { t += 1 / 60; renderer.render(mockFrame(t, 1 / 60), camera(q.get('view') ?? 'wide'), options); requestAnimationFrame(loop); };
  loop();
} else {
  const names = (q.get('view') ?? 'wide').split(',');
  const t = num('t', 2), samples = num('samples', 8);
  const frame: FrameInput = mockFrame(t, num('dt', 1 / 60));
  if (scene.has('overlay')) options.overlay = mockOverlay(frame);
  renderer.render(frame, camera(names[0]!), options);
  await renderer.readyPromise;
  const shots: { name: string; png: string }[] = [];
  for (const name of names) {
    const t0 = performance.now();
    // `warm` plays that many frames up to the moment, as the game would; `samples` then averages the frozen moment.
    const warm = num('warm', 0), dt = num('dt', 1 / 60);
    for (let i = warm; i >= 0 && warm; i--) renderer.render(mockFrame(t - i * dt, dt), camera(name), options);
    if (samples) renderer.capture(frame, camera(name), { ...options, samples });
    if (scene.has('pick')) for (const [x, y] of [[0.5, 0.5], [0.3, 0.6], [0.7, 0.4]] as const) console.log(name, x, y, JSON.stringify(renderer.pick(x * w, y * h)));
    shots.push({ name, png: canvas.toDataURL('image/png') });
    console.log(`${name}: ${((performance.now() - t0) / Math.max(samples, 1)).toFixed(0)} ms a sample, ${renderer.three.info.render.calls} calls, ${renderer.three.info.render.triangles} triangles`);
  }
  window.__shots = shots;
}
