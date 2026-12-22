import { Crane } from '../../app/camera';
import { memory } from './memory';
import * as THREE from 'three';
import type { Batch } from '../surfaces';
import { levelsOf, pickLevel } from '../lod';
import { TIERS } from '../quality';
import { draw } from '../sun';
import { createRenderer, type CameraState, type DebugView, type FrameInput, type RenderOptions, type ScarView, type ShardDef, type Vec3 } from '../index';
import { gunMoment, gunView } from './guns';
import { openAreas } from '../../world/area';
import { fixture, mockFrame, mockOverlay, model, near, openMock, placed, scene, views, world } from './mock';

interface Shot { name: string; png: string }
declare global { interface Window { shoot: (query: string) => Promise<Shot[]> } }

const canvas = document.querySelector<HTMLCanvasElement>('#view')!;
const page = new URLSearchParams(location.search);
const renderer = createRenderer(canvas, page.get('assets') ?? './assets/', { compress: page.get('press') === 'halve' ? 'halve' : page.has('press') ? 'pack' : 'none', rehearse: page.has('rehearse'), outside: page.has('world'), ...(page.has('budget') ? { budget: Number(page.get('budget')) } : {}) });
if (page.has('world')) openMock(await openAreas(page.get('world')!.split(',')));
/** `~x_y_z_yaw_tilt_tall`: the app's own camera, as takes give it. */
const craned = (name: string): CameraState | null => {
  if (!name.startsWith('~')) return null;
  const [x, y, z, yaw, tilt, tall] = name.slice(1).split('_').map(Number) as [number, number, number, number, number, number], crane = new Crane();
  crane.set({ at: [x, y, z], yaw, tilt, tall });
  return crane.state();
};
const camera = (name: string): CameraState => craned(name) ?? gunView(name, innerWidth / innerHeight) ?? placed(name) ?? (name.includes(',') ? near(name) : views[name]) ?? views.wide!;

/** Reads what `tools/damage` wrote: every array in the JSON is [byte offset, length] in the .bin beside it. */
async function load<T>(name: string): Promise<T[]> {
  const at = `/@fs/tmp/render/fixture/${name}`, [list, bin] = await Promise.all([fetch(`${at}.json`).then((r) => r.json()), fetch(`${at}.bin`).then((r) => r.arrayBuffer())]);
  const read = (v: unknown, k: string): unknown => (k === 'pose' ? v : Array.isArray(v) ? new (k === 'index' ? Uint32Array : Float32Array)(bin, v[0], v[1])
    : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([key, x]) => [key, read(x, key)])) : v);
  return (list as unknown[]).map((x) => read(x, '') as T);
}

const moments = new Map<string, Promise<FrameInput>>();
/** Reads what `tools/capture.mjs only=moment` kept. */
async function moment(file: string): Promise<FrameInput> {
  const buf = await fetch(`/@fs${file}`).then((r) => r.arrayBuffer()), head = buf.byteLength - new Uint32Array(buf, 0, 1)[0]!, types = { Float32Array, Float64Array, Uint32Array, Uint16Array, Uint8Array, Int32Array };
  return JSON.parse(new TextDecoder().decode(new Uint8Array(buf, head)), (_, v) => (v?.$ ? new types[v.$ as keyof typeof types](buf, 8 + v.at, v.n) : v));
}

async function setup(q: URLSearchParams): Promise<RenderOptions> {
  scene.clear();
  for (const s of (q.get('scene') ?? '').split(',')) scene.add(s);
  if (scene.has('scars') && !fixture.scars.length) fixture.scars = await load<ScarView>('scars');
  if (scene.has('ruin') && !fixture.glass.length) {
    const defs = await load<ShardDef & { pose: number[] }>('glass'), first = world.shardDefs.length;
    (world.shardDefs as ShardDef[]).push(...defs);
    fixture.glass = new Float32Array(defs.flatMap((d, i) => [first + i, ...d.pose]));
  }
  model.pose = q.get('pose');
  model.face = q.get('face')?.split(',').map(Number) ?? null;
  model.at = (q.get('at') ?? '4.8,0.1,-90').split(',').map(Number) as [number, number, number];
  fixture.gun = q.has('gun') ? await gunMoment(q.get('gun')!) : null;
  // `tier` holds one level of quality; it counts for `warm` frames only, because a capture is always at its finest.
  if (q.has('tier')) Object.assign(renderer, { governor: { tier: TIERS[Number(q.get('tier'))], frame() {} } });
  renderer.resize(innerWidth, innerHeight, Number(q.get('scale') ?? 1), Number(q.get('screen') ?? 1));
  return { ev: Number(q.get('ev') ?? 9.9), haze: Number(q.get('haze') ?? 1), detail: Number(q.get('detail') ?? 1), ...(q.has('debug') ? { debug: q.get('debug') as DebugView } : {}) };
}

/** Looks for pixels that are not numbers in what `n` frames leave behind. One is enough for a black square. */
function bad(n: number, play: (i: number) => void): void {
  const own = renderer as unknown as Record<'g' | 'aoRaw' | 'ao' | 'lit' | 'ssr' | 'hdr' | 'air', THREE.WebGLRenderTarget>;
  const parts = [['normals', own.g, 1], ['movement', own.g, 2], ['baked light', own.g, 3], ['corner shade', own.aoRaw, 0], ['corner shade, filtered', own.ao, 0], ['light', own.lit, 0], ['reflections', own.ssr, 0], ['air', own.air, 0], ['picture', own.hdr, 0]] as const;
  for (let i = 0; i < n; i++) {
    play(i);
    for (const [name, rt, k] of parts) {
      const data = new Uint16Array(rt.width * rt.height * 4), at: string[] = []; let count = 0;
      renderer.three.readRenderTargetPixels(rt, 0, 0, rt.width, rt.height, data, undefined, k);
      for (let j = 0; j < data.length; j++) if ((data[j]! & 0x7c00) === 0x7c00) { count++; if (at.length < 4) at.push(`${(j >> 2) % rt.width}, ${rt.height - 1 - Math.floor((j >> 2) / rt.width)} channel ${j & 3}`); }
      if (!count) continue;
      const id = new Uint16Array(4), [x, y] = at[0]!.split(/[ ,]+/).map(Number) as [number, number], k2 = own.g.width / rt.width;
      renderer.three.readRenderTargetPixels(own.g, x * k2, own.g.height - 1 - y * k2, 1, 1, id, undefined, 2);
      const [kind, index] = [THREE.DataUtils.fromHalfFloat(id[2]!), THREE.DataUtils.fromHalfFloat(id[3]!)];
      console.log(`frame ${i}: ${count} bad values in ${name} of ${rt.width}x${rt.height}, at ${at.join('; ')}, on a ${['room', 'prop', 'person', 'gun', 'round', 'shard', 'pane'][kind % 16]} ${index + 2048 * Math.floor(kind / 16)}`);
    }
  }
}

/** Renders each named view. `warm` plays that many frames up to the moment, with the camera moving `slide=x_z` metres a frame, every other frame thrice as far;
 * `samples` averages the frozen moment. */
window.shoot = async (query) => {
  const q = new URLSearchParams(query), num = (k: string, d: number) => Number(q.get(k) ?? d);
  const options = await setup(q), t = num('t', 2), dt = num('dt', 1 / 60), samples = num('samples', 8), warm = num('warm', 0), shots: Shot[] = [];
  const file = q.get('file'), kept = scene.has('moment') && file ? await (moments.get(file) ?? moments.set(file, moment(file)).get(file)!) : null;
  // `drop=clouds,glow` leaves those parts of the moment out, to find which one a fault comes from.
  if (kept) for (const k of (q.get('drop') ?? '').split(',').filter(Boolean)) if (k === 'wounds') for (const p of kept.people) Object.assign(p, { wounds: new Float32Array(0) }); else Object.assign(kept, { [k]: new Float32Array(0) });
  const frame = kept ?? mockFrame(t, dt), before = (i: number) => (kept ? { ...kept, paused: true } : mockFrame(t - i * dt, dt));
  if (scene.has('overlay')) options.overlay = mockOverlay(frame);
  renderer.render(frame, camera('wide'), options);
  await renderer.readyPromise;
  renderer.clock.blocking = q.has('profile'); renderer.clock.spent.clear();
  const cams = (q.get('cam') ?? '').split(';').filter(Boolean);
  for (const [k, name] of (cams.length ? cams : (q.get('view') ?? 'wide').split(',')).entries()) {
    if (q.has('cpu')) {
      // What the main thread spends, with the GPU idle before each frame.
      const spent: number[] = [], gl = renderer.three.getContext();
      for (let i = 0; i < num('cpu', 40); i++) {
        const f = mockFrame(t + i * dt, dt); gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4)); await new Promise((go) => setTimeout(go, 5));
        const from = performance.now(); renderer.render(f, camera(name), options); spent.push(performance.now() - from);
      }
      const sorted = spent.slice(3).sort((a, b) => a - b);
      console.log(`${name}: main thread ${sorted[sorted.length >> 1]!.toFixed(1)} ms, worst ${sorted.at(-1)!.toFixed(1)}`);
    }
    const t0 = performance.now();
    const slide = (q.get('slide') ?? '0_0').split('_').map(Number) as [number, number];
    for (let i = warm; i >= 0 && warm; i--) {
      const c = camera(name), d = i * 2 - (i & 1), back = ([x, y, z]: Vec3): Vec3 => [x - slide[0] * d, y, z - slide[1] * d];
      renderer.render(before(i), { ...c, position: back(c.position), target: back(c.target) }, options);
    }
    if (q.has('bad')) bad(num('bad', 30), (i) => { const c = camera(name), o = (i % 7) * 0.003; renderer.render(before(i), { ...c, position: [c.position[0] + o, c.position[1], c.position[2] - o] }, options); });
    if (samples) renderer.capture(frame, camera(name), { ...options, samples });
    if (scene.has('pick')) for (const [x, y] of [[0.5, 0.5], [0.3, 0.6], [0.7, 0.4]] as const) console.log(name, x, y, JSON.stringify(renderer.pick(x * innerWidth, y * innerHeight)));
    shots.push({ name: cams.length ? String(k) : name.replaceAll('/', '~'), png: canvas.toDataURL('image/png') });
    console.log(`tier ${TIERS.indexOf((renderer as unknown as { governor: { tier: (typeof TIERS)[number] } | null }).governor?.tier ?? TIERS[0]!)}, ${renderer.three.domElement.width}x${renderer.three.domElement.height}`);
    console.log(`${name}: ${((performance.now() - t0) / Math.max(samples, 1)).toFixed(0)} ms a sample, ${renderer.three.info.render.calls} calls, ${renderer.three.info.render.triangles} triangles`);
    if (q.has('batches')) {
      // What each draw of the surfaces costs, one at a time over the finished depth of the rest.
      const own = renderer as unknown as { batches: Batch[]; scene: THREE.Scene; view: { camera: THREE.Camera }; g: THREE.WebGLRenderTarget; clock: { drain(): void } };
      const costs = own.batches.filter((b) => b.gbuffer).map((b) => {
        own.clock.drain(); const from = performance.now(); draw(renderer.three, own.scene, own.view.camera, own.g, [b], (x) => x.gbuffer, true); own.clock.drain();
        const g = b.mesh.geometry as THREE.InstancedBufferGeometry;
        return { ms: performance.now() - from, what: `${b.placement.kind} ${b.mesh.material instanceof THREE.RawShaderMaterial ? Object.keys(b.mesh.material.defines).join('+') : ''} mat ${b.surface.mat} ${Math.round(((b.level?.count ?? g.index?.count ?? 0) / 3) * (g.isInstancedBufferGeometry ? g.instanceCount : 1))} tris dust ${b.surface.dust ?? 0}` };
      });
      console.log(costs.sort((x, y) => y.ms - x.ms).slice(0, 24).map((c) => `${c.ms.toFixed(0)} ms ${c.what}`).join('\n'));
    }
    if (q.has('memory')) console.log(memory());
    if (q.has('calls')) {
      // What one frame of play asks of the browser, part by part.
      const gl = renderer.three.getContext() as unknown as Record<string, unknown>, clock = renderer.clock, tally = new Map<string, Map<string, number>>(), own: string[] = [];
      let part = 'setup';
      const mark = clock.mark.bind(clock); clock.mark = (n) => { part = n; mark(n); };
      for (const k in gl) {
        const f = gl[k]; if (typeof f !== 'function') continue;
        const group = k.startsWith('uniform') ? 'uniforms' : /^(draw(Arrays|Elements)|bindTexture|useProgram|bindVertexArray|bindFramebuffer|bufferSubData|bufferData|texSubImage|texImage|clear$|readPixels|getError)/.exec(k)?.[0] ?? 'other';
        own.push(k); gl[k] = (...x: unknown[]) => { const t = tally.get(part) ?? tally.set(part, new Map()).get(part)!; t.set(group, (t.get(group) ?? 0) + 1); return (f as (...y: unknown[]) => unknown).apply(gl, x); };
      }
      renderer.render(before(0), camera(name), options); renderer.render(before(0), camera(name), options);
      const kinds = new Map<string, [number, number, Set<string>]>();
      for (const b of (renderer as unknown as { batches: Batch[] }).batches) if (b.gbuffer && !b.hidden) {
        const k = `${b.placement.kind} ${(b.placement as { object?: number }).object ?? ''} ${b.gbuffer.id && b.surface.map?.name}/${b.surface.mat}/${b.surface.lightMap?.uuid.slice(0, 4)}/${b.cut}/${b.surface.color ?? ''}/${b.surface.rough ?? ''}/${b.surface.grain ?? ''}/${b.surface.map?.uuid.slice(0, 4)}/${b.surface.alpha ?? ''}/${b.surface.normalScale ?? ''}`, was = kinds.get(k) ?? [0, 0, new Set<string>()];
        was[0]++; was[1] += (b.level?.count ?? b.mesh.geometry.index?.count ?? 0) / 3; was[2].add(b.mesh.geometry.attributes.position!.count + (b.sun ? 's' : '-') + ((b.mesh.geometry as THREE.InstancedBufferGeometry).instanceCount ?? 0)); kinds.set(k, was);
      }
      console.log([...kinds].sort((x, y) => y[1][0] - x[1][0]).map(([k, c]) => `${c[0]} draws ${Math.round(c[1])} tris ${k} ${[...c[2]].slice(0, 8).join(' ')}`).join('\n'));
    }
    if (q.has('meter')) { const d = new Float32Array(4); renderer.three.readRenderTargetPixels((renderer as unknown as { meters: THREE.WebGLRenderTarget[] }).meters[1]!, 0, 0, 1, 1, d); console.log(`${name}: lens opened by ${d[0]!.toFixed(2)} stops, light ${d[1]!.toFixed(2)}`); }
    if (q.has('tally')) {
      // Where the triangles are.
      const sums = new Map<string, number>();
      for (const b of (renderer as unknown as { batches: Batch[] }).batches) {
        const g = b.mesh.geometry, copies = (g as THREE.InstancedBufferGeometry).isInstancedBufferGeometry ? (g as THREE.InstancedBufferGeometry).instanceCount : 1;
        const tris = (l: { count: number } | null) => ((l?.count ?? g.index?.count ?? 0) / 3) * copies, name = `${b.placement.kind} ${b.mesh.name || g.name}`;
        if (b.gbuffer) sums.set(`${name} seen`, (sums.get(`${name} seen`) ?? 0) + tris(b.level));
        if (b.sun) sums.set(`${name} sun`, (sums.get(`${name} sun`) ?? 0) + tris(levelsOf(g) ? pickLevel(levelsOf(g)!, 0.0006) : null));
      }
      console.log(name + ' ' + [...sums].sort((a, b) => b[1] - a[1]).slice(0, 40).map(([k, n]) => `${k} ${Math.round(n / 1000)}k`).join(', '));
    }
    if (renderer.clock.blocking) { console.log(`${name} ` + [...renderer.clock.spent].map(([k, ms]) => `${k} ${ms.toFixed(0)}`).join(', ')); renderer.clock.spent.clear(); }
  }
  return shots;
};

const q = new URLSearchParams(location.search);
if (q.has('live')) {
  const options = await setup(q);
  let t = 0;
  const loop = () => { t += 1 / 60; renderer.render(mockFrame(t, 1 / 60), camera(q.get('view') ?? 'wide'), options); requestAnimationFrame(loop); };
  loop();
}
