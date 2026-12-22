import * as THREE from 'three';
import { build, Pass, daylightRGB, depthTexture, glsl, target, u, whiteBalance, type Uniforms } from './gl';
import lightChunk from './glsl/light.glsl?raw';
import probesChunk from './glsl/probes.glsl?raw';
import postChunk from './glsl/post.glsl?raw';
import holdChunk from './glsl/hold.glsl?raw';
import meterFs from './glsl/meter.frag.glsl?raw';
import lightingFs from './glsl/lighting.frag.glsl?raw';
import faceChunk from './glsl/face.glsl?raw';
import sunMaskFs from './glsl/sunmask.frag.glsl?raw';
import sunFilterFs from './glsl/sunfilter.frag.glsl?raw';
import aoFs from './glsl/ao.frag.glsl?raw';
import aoFilterFs from './glsl/aofilter.frag.glsl?raw';
import ssrFs from './glsl/ssr.frag.glsl?raw';
import compositeFs from './glsl/composite.frag.glsl?raw';
import taaFs from './glsl/taa.frag.glsl?raw';
import bloomDownFs from './glsl/bloomdown.frag.glsl?raw';
import aroundFs from './glsl/around.frag.glsl?raw';
import bloomUpFs from './glsl/bloomup.frag.glsl?raw';
import toneFs from './glsl/tone.frag.glsl?raw';
import copyFs from './glsl/copy.frag.glsl?raw';
import nearTilesFs from './glsl/neartiles.frag.glsl?raw';
import dofFs from './glsl/dof.frag.glsl?raw';
import tileFs from './glsl/tilemax.frag.glsl?raw';
import pickFs from './glsl/pick.frag.glsl?raw';
import skyChunk from './glsl/sky.glsl?raw';
import motionFs from './glsl/motionblur.frag.glsl?raw';
import type { CameraState, CutGroup, DebugView, FrameInput, PickResult, RenderOptions, RoomSpec, Vec3, WorldDefs } from './frame';
import { STRIDE } from './frame';

import { Air } from './air';
import { Aside, limbs } from './aside';
import { Blood } from './blood';
import { GpuClock, Pace } from './clock';
import { Flash } from './flash';
import { Glass } from './glass';
import { Lenses } from './lenses';
import { ProbeGi } from './gi';
import { MarkTable } from './marks';
import { Meter } from './meter';
import { Outside } from './outside';
import { StreetPanes } from './panes';
import { Reflections } from './reflections';
import { rehearsal } from './rehearse';
import { Overlay } from './overlay';
import { Rafts } from './rafts';
import { Scars } from './scars';
import { Shards } from './shards';
import { Occluders } from './occluders';
import { foldWeights, Skeletons } from './people';
import { Drapery } from './soft/hang';
import { PoseTable } from './poses';
import { TexturePress, type Packing } from './press';
import { SunShadow, draw } from './sun';
import { clearFilm, Kind, SurfaceFactory, type Batch } from './surfaces';
import { FINEST, Governor, PICTURE, sharpness, TIERS, type Tier } from './quality';
import { Veil } from './veil';
import { View } from './view';
import { levelsOf, pickLevel } from './lod';
import { loadWorld, ROUND_STEPS, type Leaning, type Loaded } from './world';

export interface Renderer {
  render(frame: FrameInput, camera: CameraState, options?: RenderOptions): void;
  /** Size of the canvas on the page. `scale` is the share of its pixels along an edge that get shaded; `screen` is how many the screen has for one of the page's. */
  resize(width: number, height: number, scale?: number, screen?: number): void;
  resetHistory(): void;
  /** The surface under a canvas pixel in the last picture. Waits for the GPU, so call it before drawing the next frame. */
  pick(x: number, y: number): PickResult | null;
  /** The same without the wait; the answer comes a frame or so later. */
  pickLater(x: number, y: number): Promise<PickResult | null>;
  /** Averages `samples` jittered frames of a frozen moment. */
  capture(frame: FrameInput, camera: CameraState, options?: RenderOptions & { samples?: number }): void;
  readonly readyPromise: Promise<void>;
  /** Done when the world of the last frame has been loaded. */
  readonly loading: Promise<void>;
  /** GPU time by section, where the browser has a timer. */
  readonly clock: GpuClock;
  readonly pace: Pace;
  readonly three: THREE.WebGLRenderer;
  readonly state: PictureState;
  /** Draws the moments in turn, `count` pictures at one level of quality, waiting for the GPU after each. With `split`, after every part of it. Milliseconds. */
  time(moments: readonly FrameInput[], camera: CameraState, level: number, count: number, split?: boolean): Timing;
  /** Draws the shapes of the last picture again in ways that leave something out, to tell what they cost: `asked` on this thread, `done` with the GPU. Milliseconds. */
  dissect(count: number): { name: string; asked: number; done: number }[];
}
/** `flow` is what a picture takes when the next is begun without waiting, as in play. */
export interface Timing extends PictureState { whole: number[]; flow: number; parts: Map<string, number> }
/** What the last picture was made of. */
export interface PictureState { /** Index into `TIERS`. */ level: number; width: number; height: number; draws: number; triangles: number; packed: boolean }

const TILE = 24;
/** As in hold.glsl. */
const LIGHT_LEVELS = 6;
/** Where in `PersonView.face` the weight of each blend shape of `FACE` stands. */
const PULLS = [0, 1, 2, 6, 7, 8, 9, 10] as const;
/** Anything wider than this many metres from its middle is a wall, a floor or the street. */
const BROAD = 2.2;
/** The camera is set for midday daylight, so the low sun stays warm and the sky a little blue. */
const WHITE = 5400;
const SPHERE = new THREE.Sphere();
const DEBUG: Record<Exclude<DebugView, 'linear'>, number> = { albedo: 1, normal: 2, rough: 3, irradiance: 4, ao: 5, sun: 6, ssr: 7, velocity: 9, air: 10, flash: 11 };

export interface RendererSetup {
  /** 'none' keeps pictures as they came, for machines where packing them takes longer than drawing them. */
  compress?: Packing;
  /** Milliseconds from one picture to the next. The renderer then picks the finest quality that keeps up. Left out, it is always the finest. */
  budget?: number;
  /** false skips the hidden first run that builds every shader, for tools that only want a still. */
  rehearse?: boolean;
  /** true also draws the places round the shop that a world names in `areas`. */
  outside?: boolean;
}
export function createRenderer(canvas: HTMLCanvasElement, assetsBase: string, setup: RendererSetup = {}): Renderer {
  build.outside = setup.outside ?? false;
  return new ShopRenderer(canvas, assetsBase, setup.compress ?? 'pack', setup.budget, setup.rehearse ?? true);
}

/** Noise as grain has it: each speck a little over a pixel wide. The mean of four throws, so it falls off like a bell. */
function filmGrain(): THREE.DataTexture {
  const N = 256, d = new Uint8Array(N * N), raw = Float32Array.from({ length: N * N * 2 }, () => Math.random()), at = (x: number, y: number) => raw[((y & 255) * N + (x & 255)) * 2]!;
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) d[y * N + x] = ((at(x, y) + raw[(y * N + x) * 2 + 1]! + 0.5 * (at(x + 1, y) + at(x, y + 1))) / 3) * 255;
  const t = new THREE.DataTexture(d, N, N, THREE.RedFormat); t.needsUpdate = true;
  return t;
}

function join(list: readonly Float32Array[]): Float32Array {
  const all = new Float32Array(list.reduce((n, a) => n + a.length, 0));
  let n = 0;
  for (const a of list) { all.set(a, n); n += a.length; }
  return all;
}

class ShopRenderer implements Renderer {
  readonly three: THREE.WebGLRenderer;
  private readonly view = new View();
  private readonly sun = new SunShadow();
  private readonly marks = new MarkTable();
  private readonly poses = new PoseTable();
  private readonly gi: ProbeGi;
  private readonly factory: SurfaceFactory;
  private readonly outside = build.outside ? new Outside(this.sun) : null;
  private readonly outsideFactory: SurfaceFactory;
  private readonly shared: Uniforms;
  private readonly lightU: Uniforms;
  private readonly scene = new THREE.Scene();
  private readonly overlay = new THREE.Scene();
  private batches: Batch[] = [];
  private fixed: Batch[] = [];
  private films: THREE.Mesh[] = [];
  private world: WorldDefs | null = null;
  private pending: Promise<void> = Promise.resolve();
  private settled!: () => void;
  readonly readyPromise = new Promise<void>((done) => { this.settled = done; });

  private pageW = 1; private pageH = 1; private outW = 0; private outH = 0; private w = 0; private h = 0;
  private g!: THREE.WebGLRenderTarget; private depth!: THREE.DepthTexture;
  private aoRaw!: THREE.WebGLRenderTarget; private ao!: THREE.WebGLRenderTarget; private sunMask!: [THREE.WebGLRenderTarget, THREE.WebGLRenderTarget];
  private lit!: THREE.WebGLRenderTarget; private ssr!: THREE.WebGLRenderTarget; private hdr!: THREE.WebGLRenderTarget;
  private history!: [THREE.WebGLRenderTarget, THREE.WebGLRenderTarget];
  private bloom: THREE.WebGLRenderTarget[] = [];
  private leaning: Leaning[] = [];
  private readonly aside = new Aside();
  private cartons: Loaded['cartons'] = [];
  private meters = [0, 1].map(() => target(1, 1, [{ type: THREE.FloatType, filter: THREE.NearestFilter }])) as [THREE.WebGLRenderTarget, THREE.WebGLRenderTarget];
  private metered = false;
  private around!: THREE.WebGLRenderTarget; private near!: THREE.WebGLRenderTarget;
  private picture!: [THREE.WebGLRenderTarget, THREE.WebGLRenderTarget];
  private tiles!: [THREE.WebGLRenderTarget, THREE.WebGLRenderTarget];
  private occlusion!: THREE.WebGLRenderTarget; private air!: THREE.WebGLRenderTarget;

  private readonly pass: Record<'ao' | 'aoFilter' | 'sunMask' | 'sunFilter' | 'light' | 'ssr' | 'composite' | 'taa' | 'copy' | 'dof' | 'near' | 'tiles' | 'motion' | 'down' | 'up' | 'around' | 'meter' | 'tone', Pass>;
  private readonly tex: Record<'gAlbedo' | 'gNormal' | 'gMotion' | 'gIndirect' | 'gParams' | 'gDepth' | 'uAo' | 'uSun' | 'uRaw' | 'uLit' | 'uSsr' | 'uOcclusion' | 'uAir' | 'uLight' | 'uAround', THREE.IUniform<THREE.Texture | null>>;
  private readonly flash: Flash;
  private readonly haze: Air;
  private readonly veil: Veil;
  private readonly glass: Glass;
  private readonly lenses = new Lenses();
  private readonly occluders: Occluders;
  private readonly shards: Shards;
  private readonly scars: Scars;
  private readonly rafts: Rafts;
  private readonly physics: Overlay;
  private readonly pickRt = target(2, 1, [{ type: THREE.FloatType, filter: THREE.NearestFilter }]);
  private readonly pickPass: Pass;
  private readonly skeletons = new Skeletons();
  private readonly drapery = new Drapery();
  private readonly blood = new Blood(this.skeletons.uniform);
  private faces: THREE.IUniform<number[]>[] = [];
  private folds: Awaited<ReturnType<typeof loadWorld>>['folds'] = [];
  private readonly mirrors = new Reflections();
  private readonly probesU = this.mirrors.uniforms;
  private readonly debug = u(0);
  private readonly out = u(new THREE.Vector2());
  private frame = 0;
  private readonly meter = new Meter();
  private readonly press: TexturePress;
  private reset = true;
  private lastTime = NaN;
  private lastEv = 0;
  private prev: { bodies: Float32Array; rounds: Float32Array; shards: Float32Array; scars: Float32Array; guns: Float32Array } | null = null;
  private giDirty = true;
  private mirrorsDirty = true;

  readonly clock: GpuClock;
  readonly pace: Pace;
  private readonly governor: Governor | null;
  private most = 1; private screen = 1; private pixels: number = PICTURE.full;
  private lastFrame = 0;
  private mode: 'play' | 'capture' | 'trial' = 'play';
  /** Everything is on the GPU. Until then the canvas stays black. */
  private open = false;

  constructor(canvas: HTMLCanvasElement, private readonly assetsBase: string, compress: Packing, private readonly budget: number | undefined, private readonly rehearses: boolean) {
    const r = new THREE.WebGLRenderer({ canvas, antialias: false, alpha: false, depth: false, stencil: false, powerPreference: 'high-performance' });
    r.autoClear = false;
    r.sortObjects = false;
    r.info.autoReset = false;
    r.setPixelRatio(1);
    r.setClearColor(0x000000, 0);
    this.three = r;
    this.clock = new GpuClock(r);
    this.pace = new Pace(r);
    this.governor = budget ? new Governor(budget) : null;
    this.press = new TexturePress(r, compress);
    this.scene.matrixWorldAutoUpdate = this.overlay.matrixWorldAutoUpdate = false;

    if (this.outside) Object.assign(this.view.uniforms, this.outside.uniforms);
    Object.assign(this.view.uniforms, this.aside.uniforms);
    this.shared = { ...this.view.uniforms, ...this.marks.uniforms, uSunDir: u(this.sun.dir), uPoses: this.poses.uniform, uBones: this.skeletons.uniform, ...this.drapery.uniforms };
    this.lightU = {
      ...this.shared,
      uSunDepth: u(this.sun.map), uSunGlass: u<THREE.Texture | null>(null), uSunMatrix: u(this.sun.matrix), uSunScale: u(this.sun.scale), uSunRight: u(this.sun.right), uSunUp: u(this.sun.up), uSunE: u(new THREE.Vector3()), uSkyE: u(new THREE.Vector3()),
      uFlashOn: u(0), uHold: u(1), uGi: u<THREE.Texture | null>(null), uFlashGi: u<THREE.Texture | null>(null), ...this.outside?.light,
    };
    const t = () => u<THREE.Texture | null>(null);
    this.tex = { gAlbedo: t(), gNormal: t(), gMotion: t(), gIndirect: t(), gParams: t(), gDepth: t(), uAo: t(), uSun: t(), uRaw: t(), uLit: t(), uSsr: t(), uOcclusion: t(), uAir: t(), uLight: t(), uAround: t() };
    this.flash = new Flash();
    this.gi = new ProbeGi(this.lightU, this.flash.uniforms);
    this.lightU.uFlashGi!.value = this.gi.flash.texture;

    this.factory = new SurfaceFactory(this.shared, this.sun.casterUniforms, this.flash.casterUniforms, this.blood.uniforms, this.press);
    this.outsideFactory = new SurfaceFactory({ ...this.shared, ...this.outside?.marks.uniforms }, this.sun.casterUniforms, this.flash.casterUniforms, this.blood.uniforms, this.press, { AREA: '' });
    this.haze = new Air(this.lightU, this.tex, this.flash.uniforms, this.probesU, this.out);
    this.veil = new Veil({ ...this.lightU, ...this.flash.uniforms, ...this.haze.box, ...this.haze.lens }, this.tex, this.out, this.sun.dir);
    this.glass = new Glass(this.lightU, this.tex, this.flash.uniforms, this.probesU, this.sun);
    if (this.outside) this.outside.panes = new StreetPanes({ ...this.lightU, ...this.tex, ...this.probesU });
    this.occluders = new Occluders(this.lightU, this.tex);
    this.lightU.uSunGlass!.value = this.glass.map.texture;
    const all = { ...this.lightU, ...this.tex, ...this.flash.uniforms, ...this.probesU, uDebug: this.debug, uOutSize: this.out };
    this.pass = {
      ao: new Pass('ao', glsl(lightChunk, aoFs), { ...all, uRadius: u(0.42) }),
      aoFilter: new Pass('ao-filter', glsl(aoFilterFs), all),
      sunMask: new Pass('sun-mask', glsl(lightChunk, faceChunk, sunMaskFs), all),
      sunFilter: new Pass('sun-filter', glsl(sunFilterFs), { ...all, uRaw2: t(), uStride: u(new THREE.Vector2()) }),
      light: new Pass('lighting', glsl(lightChunk, faceChunk, ...(this.outside ? [skyChunk] : []), lightingFs), { ...all, uBackdrop: u(new THREE.Color(0.010, 0.0086, 0.0074)) }),
      ssr: new Pass('ssr', glsl(ssrFs), all),
      composite: new Pass('composite', glsl(lightChunk, probesChunk, holdChunk, compositeFs), all),
      taa: new Pass('taa', glsl(postChunk, taaFs), { ...all, ...this.haze.lens, uColor: t(), uHistory: t(), uWho: t(), uStill: u(0), uReset: u(1), uHistoryScale: u(1) }),
      copy: new Pass('copy', glsl(copyFs), { uSource: t() }),
      dof: new Pass('dof', glsl(dofFs), { ...all, uSource: t(), uNear: t() }),
      near: new Pass('near-blur', glsl(nearTilesFs), { ...all, uSource: t(), uTile: u(16) }),
      tiles: new Pass('tile-max', glsl(tileFs), { ...all, uSource: t(), uStage: u(0), uShutter: u(0.5), uTile: u(TILE) }),
      motion: new Pass('motion-blur', glsl(motionFs), { ...all, uSource: t(), uTiles: t(), uShutter: u(0.5) }),
      down: new Pass('bloom-down', glsl(holdChunk, bloomDownFs), { ...all, uSource: t(), uFirst: u(0) }),
      up: new Pass('bloom-up', glsl(bloomUpFs), { ...all, uSource: t(), uWeight: u(0.5) }, { blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcColorFactor }),
      around: new Pass('around', glsl(holdChunk, aroundFs), { ...all, uCells: u(new THREE.Vector2()) }),
      meter: new Pass('meter', glsl(holdChunk, meterFs), { ...all, uWas: t(), uEase: u(1), ...this.outside?.uniforms }),
      tone: new Pass('tone', glsl(postChunk, holdChunk, toneFs), { ...all, uMeter: t(), uSource: t(), uBloom: t(), uGrain: u(0.012), uFilmGrain: u(filmGrain()), uLinear: u(0), uWhite: u(whiteBalance(WHITE)) }),
    };
    this.pass.up.material.blendDst = THREE.OneFactor;
    this.shards = new Shards(this.factory, this.lightU, this.tex, this.probesU, this.flash.uniforms, { ...this.glass.own, ...this.glass.film });
    this.scars = new Scars(this.factory);
    this.rafts = new Rafts(this.lightU, this.tex, this.probesU, this.sun.casterUniforms);
    this.glass.shade(this.rafts.shade);
    this.physics = new Overlay(this.view.uniforms, this.tex, this.out);
    this.pickPass = new Pass('pick', glsl(pickFs), { ...this.view.uniforms, ...this.tex, uAt: u(new THREE.Vector2()) });
    this.resize(canvas.width || 1280, canvas.height || 800);
  }

  resize(pageW: number, pageH: number, scale = 1, screen = 1): void {
    const k = screen === 1 ? 1 : sharpness(pageW, pageH, screen, this.pixels), width = Math.round(pageW * k), height = Math.round(pageH * k);
    this.most = scale; this.screen = screen; this.pageW = pageW; this.pageH = pageH;
    if (width !== this.outW || height !== this.outH) {
      this.outW = width; this.outH = height;
      this.three.setSize(width, height, false);
      for (const rt of [...(this.history ?? []), ...(this.picture ?? []), ...this.bloom]) rt.dispose();
      this.history = [0, 1].map(() => target(width, height, [{}, {}, { type: THREE.UnsignedByteType, filter: THREE.NearestFilter }])) as [THREE.WebGLRenderTarget, THREE.WebGLRenderTarget];
      this.picture = [target(width, height, [{}]), target(width, height, [{}])];
      this.bloom = []; this.around?.dispose();
      for (let i = 0, bw = width, bh = height; i < 6; i++) { bw = Math.max(2, bw >> 1); bh = Math.max(2, bh >> 1); this.bloom.push(target(bw, bh, [{}])); }
      this.near?.dispose(); this.near = target(Math.ceil(width / 16), Math.ceil(height / 16), [{ format: THREE.RedFormat }]);
      const cells = this.pass.around.material.uniforms.uCells!.value.set(this.bloom[3]!.width, this.bloom[3]!.height) as THREE.Vector2;
      this.around = target(cells.x * LIGHT_LEVELS, cells.y, [{}]); this.tex.uAround.value = this.around.texture;
      this.out.value.set(width, height);
      this.veil.resize(width, height);
      this.reset = true;
    }
    this.retier();
  }

  /** Sets how many pixels are shaded. The history is kept at full size, so this does not show. */
  private rescale(scale: number): void {
    const w = Math.max(16, Math.round(this.outW * scale)), h = Math.max(16, Math.round(this.outH * scale));
    if (w === this.w && h === this.h) return;
    this.w = w; this.h = h;
    for (const rt of [this.g, this.aoRaw, this.ao, this.lit, this.ssr, this.hdr, this.occlusion, this.air, ...(this.sunMask ?? []), ...(this.tiles ?? [])]) rt?.dispose();
    const half = THREE.HalfFloatType, near = THREE.NearestFilter, w2 = Math.ceil(w / 2), h2 = Math.ceil(h / 2);
    this.depth = depthTexture(w, h);
    this.g = target(w, h, [
      { type: THREE.UnsignedByteType, filter: near }, { type: half, filter: near }, { type: half, filter: near },
      { type: half, filter: near }, { type: THREE.UnsignedByteType, filter: near },
    ], this.depth);
    this.aoRaw = target(w2, h2, [{ type: half, filter: near }]);
    this.ao = target(w2, h2, [{ type: half, filter: near }]);
    this.sunMask = [0, 1].map(() => target(w, h, [{ type: THREE.UnsignedByteType, filter: near }])) as [THREE.WebGLRenderTarget, THREE.WebGLRenderTarget];
    this.lit = target(w, h, [{}, { format: THREE.RedFormat, filter: near }]);
    this.ssr = target(w2, h2, [{}]);
    this.hdr = target(w, h, [{}]);
    const tw = Math.ceil(w / TILE), th = Math.ceil(h / TILE);
    this.tiles = [target(tw, th, [{ type: half, format: THREE.RGFormat, filter: near }]), target(tw, th, [{ type: half, format: THREE.RGFormat }])];
    this.occlusion = target(w2, h2, [{ type: THREE.UnsignedByteType, format: THREE.RedFormat, filter: near }]);
    this.air = target(w2, h2, [{}]);
    const [a, n, m, e, p] = this.g.textures;
    this.tex.gAlbedo.value = a!; this.tex.gNormal.value = n!; this.tex.gMotion.value = m!; this.tex.gIndirect.value = e!; this.tex.gParams.value = p!;
    this.tex.gDepth.value = this.depth; this.tex.uRaw.value = this.aoRaw.texture; this.tex.uAo.value = this.ao.texture;
    this.tex.uLit.value = this.lit.texture; this.tex.uLight.value = this.lit.textures[1]!; this.tex.uSsr.value = this.ssr.texture; this.tex.uOcclusion.value = this.occlusion.texture; this.tex.uAir.value = this.air.texture;
  }

  /** Once a frame while playing: the render scale follows what the last frames cost. */
  private keepUp(): void {
    const now = performance.now();
    if (this.lastFrame) this.governor!.frame(now - this.lastFrame, this.pace.took);
    this.lastFrame = now;
    this.retier();
  }

  private fixedTier: Tier | null = null;
  private get tier(): Tier { return this.fixedTier ?? (this.governor && this.mode !== 'capture' ? this.governor.tier : FINEST); }
  get state(): PictureState { const { calls, triangles } = this.three.info.render; return { level: TIERS.indexOf(this.tier), width: this.w, height: this.h, draws: calls, triangles, packed: this.press.able }; }

  time(moments: readonly FrameInput[], camera: CameraState, level: number, count: number, split = false): Timing {
    const clock = this.clock, whole: number[] = [], parts = new Map<string, number[]>(), WARM = 4;
    this.mode = 'trial'; this.fixedTier = TIERS[level]!; this.retier();
    for (let k = 0; k < count + WARM; k++) {
      const f = moments[k % moments.length]!;
      clock.drain(); clock.blocking = split; clock.spent.clear();
      const from = performance.now();
      this.render({ ...f, time: this.lastTime + f.dt }, camera);
      clock.drain();
      if (k < WARM) continue;
      whole.push(performance.now() - from);
      for (const [name, ms] of clock.spent) if (name !== 'frame') parts.set(name, [...(parts.get(name) ?? []), ms]);
    }
    clock.blocking = false; clock.spent.clear();
    const from = performance.now();
    for (let k = 0; k < count; k++) this.render({ ...moments[k % moments.length]!, time: this.lastTime + 1 / 60 }, camera);
    clock.drain();
    const flow = (performance.now() - from) / count, state = this.state;
    this.mode = 'play'; this.fixedTier = null; this.retier(); this.lastFrame = 0;
    return { ...state, whole, flow, parts: new Map([...parts].map(([name, ms]) => [name, ms.sort((a, b) => a - b)[ms.length >> 1]!])) };
  }

  dissect(count: number): { name: string; asked: number; done: number }[] {
    const r = this.three, whole = this.batches.map((b) => ({ b, g: b.mesh.geometry, level: b.level, range: { ...b.mesh.geometry.drawRange } }));
    const seen = (batches = this.batches) => draw(r, this.scene, this.view.camera, this.g, batches, (b) => b.gbuffer, true);
    const sparse = (work: () => void) => {
      for (const { b, g, level } of whole) if (level) b.level = { ...level, count: 3 }; else g.setDrawRange(0, 3);
      work();
      for (const { b, g, level, range } of whole) if (level) b.level = level; else g.setDrawRange(range.start, range.count);
    };
    const ways: [string, () => void][] = [
      ['nothing', () => undefined],
      ['seen', () => seen()],
      ['seen, one pixel', () => { this.g.viewport.set(0, 0, 1, 1); seen(); this.g.viewport.set(0, 0, this.w, this.h); }],
      ['seen, a triangle a draw', () => sparse(seen)],
      ['seen, people', () => seen(this.batches.filter((b) => b.placement.kind === 'skinned'))],
      ['seen, room', () => seen(this.batches.filter((b) => b.placement.kind === 'static'))],
      ['seen, things', () => seen(this.batches.filter((b) => b.placement.kind === 'instanced' || b.placement.kind === 'slotted'))],
      ['sun map', () => this.sun.render(r, this.batches, this.marks.holes)],
      ['sun map, nothing moving', () => this.sun.render(r, this.batches.filter((b) => this.sun.holds(b)), this.marks.holes)],
      ['sun map, a triangle a draw', () => sparse(() => this.sun.render(r, this.batches, this.marks.holes))],
    ];
    return ways.map(([name, work]) => {
      const asked: number[] = [], done: number[] = [];
      for (let k = 0; k < count + 1; k++) {
        this.clock.drain(); const from = performance.now(); work(); const mid = performance.now(); this.clock.drain();
        if (k) { asked.push(mid - from); done.push(performance.now() - from); }
      }
      const middle = (ms: number[]) => ms.sort((a, b) => a - b)[ms.length >> 1]!;
      return { name, asked: middle(asked), done: middle(done) };
    });
  }

  private retier(): void {
    const tier = this.tier;
    this.rescale(this.most * tier.scale);
    (this.view.uniforms.uEffort!.value as THREE.Vector4).set(...tier.effort);
  }

  resetHistory(): void { this.reset = true; this.frame = 0; this.view.reset(); this.prev = null; this.skeletons.forget(); this.drapery.forget(); this.outside?.reset(); }

  private inner: THREE.Box3 | null = null;
  private pillar: THREE.Box3 | null = null;
  /** How far the partition and the column have made way. */
  private away = { partition: 0, column: 0 };
  /** What the loaded art was made for. */
  private made = '';
  private setWorld(world: WorldDefs): void {
    const { room, areas = [], bodyMeshes, people, guns } = world, made = JSON.stringify([room, bodyMeshes, people, guns.map((g) => g.id), ...areas.map((a) => a.id)]);
    if (this.open && made === this.made) {
      // The same room from the start again: everything that was built for it still fits.
      this.world = world; this.shards.forget(); this.blood.forget(); this.aside.forget(); this.away = { partition: 0, column: 0 }; this.resetHistory(); this.lastTime = NaN;
      return;
    }
    this.made = made;
    for (const b of this.fixed) b.mesh.geometry.dispose();
    this.inner = this.pillar = null;
    this.world = world; this.open = false;
    this.sun.fit(room);
    (this.probesU.uRoomMin!.value as THREE.Vector3).set(-room.size[0] / 2, 0, -room.size[2] / 2);
    (this.probesU.uRoomMax!.value as THREE.Vector3).set(room.size[0] / 2, room.size[1], room.size[2] / 2);
    const west = room.panes.filter((p) => p.pos[0] < -room.size[0] / 2);
    const open = (z: number, y: number) => {
      // Share of a 0.75 m patch of the west wall that is window.
      let a = 0;
      for (const p of west) {
        const oz = Math.max(0, Math.min(z + 0.375, p.pos[2] + p.size[0] / 2) - Math.max(z - 0.375, p.pos[2] - p.size[0] / 2));
        const oy = Math.max(0, Math.min(y + 0.4, p.pos[1] + p.size[1] / 2) - Math.max(y - 0.4, p.pos[1] - p.size[1] / 2));
        a += (oz * oy) / (0.75 * 0.8);
      }
      return Math.min(a, 1);
    };
    this.gi.setShell(room, [
      { n: [0, 1, 0], color: [0.26, 0.245, 0.22] }, { n: [0, -1, 0], color: [0.27, 0.2, 0.135] },
      { n: [1, 0, 0], color: [0.42, 0.4, 0.34], open }, { n: [-1, 0, 0], color: [0.56, 0.47, 0.4] },
      { n: [0, 0, 1], color: [0.37, 0.31, 0.25] }, { n: [0, 0, -1], color: [0.52, 0.455, 0.38] },
    ]);
    this.giDirty = true;
    this.haze.setRoom(room);
    this.glass.setRoom(room);
    this.pending = Promise.all([loadWorld(world, this.assetsBase, this.factory, this.poses, this.drapery), this.glass.loadFilm(this.assetsBase, this.press), this.outside?.load(world, areas, this.outsideFactory, this.three)]).then(async ([loaded]) => {
      if (this.world !== world) return;
      this.gi.setBaked(loaded.grid); this.gi.setBeside(this.outside?.grid ?? null); if (this.outside) this.mirrors.setStreet(this.outside.probes);
      this.fixed = [...loaded.batches, ...(this.outside?.batches ?? [])]; this.scars.clear(); this.batches = [...this.fixed, ...this.shards.batches()]; this.faces = loaded.faces; this.folds = loaded.folds;
      this.skeletons.setPeople(loaded.specs);
      this.leaning = loaded.leaning; this.cartons = loaded.cartons;
      this.films = loaded.films.map((f) => clearFilm(f.geometry, f.person, { ...this.lightU, ...this.tex, ...this.flash.uniforms, ...this.probesU }));
      this.lenses.set(loaded.lenses, { ...this.lightU, ...this.tex, ...this.flash.uniforms, ...this.probesU });
      this.blood.setPeople(loaded.specs, loaded.blood);
      this.occluders.setWorld(loaded.specs, loaded.capsules);
      this.aside.setWorld(world);
      this.press.release();
      this.reset = true; this.giDirty = this.mirrorsDirty = true;
      if (this.rehearses) await this.rehearse(world, loaded.specs);
      if (this.world !== world) return;
      this.open = true;
      this.settled();
    });
  }

  private exposure(ev: number, room: RoomSpec): void {
    const k = 1 / (1.2 * 2 ** ev);
    this.view.uniforms.uExposure!.value = k;
    const c = daylightRGB(room.sun.kelvin), e = room.sun.lux * k;
    (this.lightU.uSunE!.value as THREE.Vector3).set(c.r * e, c.g * e, c.b * e);
    const s = daylightRGB(6200), l = 5200 * k;
    (this.lightU.uSkyE!.value as THREE.Vector3).set(s.r * l, s.g * l, s.b * l);
    this.gi.skyL.value.setRGB(s.r * l, s.g * l, s.b * l).multiplyScalar(0.42);
    this.mirrors.setExposure(k);
    this.pass.taa.material.uniforms.uHistoryScale!.value = this.lastEv ? 2 ** (this.lastEv - ev) : 1;
    if (ev !== this.lastEv) { this.giDirty = true; this.lastEv = ev; }
  }

  private settle(r: THREE.WebGLRenderer): void {
    this.lightU.uGi!.value = this.gi.still(r, this.view.uniforms.uExposure!.value as number);
    this.giDirty = false;
  }

  /** What stands free in the room. */
  private stand(group: 'partition' | 'column'): THREE.Box3 {
    const box = new THREE.Box3(), at = new THREE.Vector3();
    for (const s of this.world!.room.solids) {
      if (group === 'column' ? s.look !== group : s.cut !== group || s.shape !== 'box') continue;
      const mid = new THREE.Vector3(...s.pos!);
      if (s.shape === 'box') box.union(new THREE.Box3().setFromCenterAndSize(mid, new THREE.Vector3(...s.size!)));
      for (const p of s.points ?? []) box.expandByPoint(at.set(...p).add(mid));
    }
    return box;
  }

  /** How far a thing that stands in the room is between the lens and any of these points, 0 to 1. */
  private between(points: Vec3[], box: THREE.Box3): number {
    if (box.isEmpty()) return 0;
    const cam = this.view.camera.position, x = (box.min.x + box.max.x) / 2, half = (box.max.x - box.min.x) / 2, near = THREE.MathUtils.smoothstep;
    let most = 0;
    for (const p of points) {
      // The place on the line of sight that comes closest to its middle.
      const [dx, dz] = [p[0] - cam.x, p[2] - cam.z], wide = box.max.z - box.min.z > 4 * half;
      const s = wide ? (x - cam.x) / dx : ((x - cam.x) * dx + ((box.min.z + box.max.z) / 2 - cam.z) * dz) / (dx * dx + dz * dz);
      if (!(s > 0 && s < 1)) continue;
      const at = [cam.x + dx * s, cam.y + (p[1] - cam.y) * s, cam.z + dz * s] as const;
      const inside = Math.min(half - Math.abs(at[0] - x), at[2] - box.min.z, box.max.z - at[2], box.max.y - at[1]);
      most = Math.max(most, near(inside, -0.45, -0.1) * near(wide ? Math.abs(dx) * (1 - s) : Math.hypot(dx, dz) * (1 - s) - half, 0.05, 0.25));
    }
    return most;
  }

  /** Opens the walls in the way. True while one of them is still on its way. */
  private cuts(options: RenderOptions, frame: FrameInput, camera: CameraState): boolean {
    const room = this.world!.room, cam = this.view.camera.position, H = room.size[1], inner = this.inner ??= this.stand('partition'), pillar = this.pillar ??= this.stand('column'), keep = [...options.keep ?? [], ...limbs(options.watch ?? [], frame)];
    const auto = (nx: number, nz: number, d: number) => {
      const v = new THREE.Vector2(cam.x - nx * d, cam.z - nz * d), out = v.x * nx + v.y * nz, along = Math.abs(cam.x * nz + cam.z * nx);
      // From close by, the wall is gone before the eye is in it.
      const near = along < (nx ? room.size[2] : room.size[0]) / 2 + 0.5 ? THREE.MathUtils.smoothstep(out, -0.3, -0.1) : 0;
      return Math.max(near, THREE.MathUtils.smoothstep(out / Math.max(v.length(), 0.01), -0.05, 0.12));
    };
    const soon = options.dt === undefined ? 1 : 1 - Math.exp(-9 * options.dt);
    let moving = this.aside.update(cam, options.watch ?? [], frame, options.hold, options.dt);
    for (const [g, box] of [['partition', inner], ['column', pillar]] as const) {
      const d = this.between(keep, box) - this.away[g];
      if (Math.abs(d) < 1e-3) this.away[g] += d; else { this.away[g] += d * soon; moving = true; }
    }
    const amount: Record<CutGroup, number> = {
      west: auto(-1, 0, room.size[0] / 2), east: auto(1, 0, room.size[0] / 2), north: auto(0, -1, room.size[2] / 2), south: auto(0, 1, room.size[2] / 2),
      ceiling: THREE.MathUtils.smoothstep(cam.y, H - 0.5, H + 0.1), ...this.away,
    };
    // With the ceiling off, the walls end where it hung.
    const top = THREE.MathUtils.lerp(H + 1, H - 0.001, options.cut?.ceiling ?? amount.ceiling);
    const at = new THREE.Vector3();
    for (const l of this.leaning) {
      let stands = 0;
      for (let o = 0; o < frame.bodies.length; o += STRIDE.bodies) {
        if (frame.world.bodyMeshes[frame.bodies[o]!] !== l.mesh) continue;
        at.fromArray(frame.bodies, o + 1);
        for (const h of l.home) stands = Math.max(stands, 1 - THREE.MathUtils.smoothstep(at.distanceTo(h), 0.03, 0.2));
      }
      l.plane.value.w = THREE.MathUtils.lerp(H + 1, -0.1, (options.cut?.[l.wall] ?? amount[l.wall]) * stands);
    }
    for (const g of Object.keys(amount) as CutGroup[]) {
      const a = options.cut?.[g] ?? amount[g];
      const low = g === 'ceiling' ? -1 : 0.16;
      if (g === 'west') this.glass.own.uWestCut!.value = THREE.MathUtils.lerp(top, low, a);
      this.factory.cutPlanes[g].value.set(0, 1, 0, THREE.MathUtils.lerp(top, low, a));
    }
    if (this.outside) { this.outside.stand(camera, cam, this.w / this.h, keep, this.factory.cutPlanes); this.glass.own.uWestCut!.value = this.factory.cutPlanes.west.value.w; }
    const stands = this.factory.cutPlanes, V = this.view.uniforms;
    (V.uStands!.value as THREE.Vector4).set(stands.west.value.w, stands.east.value.w, stands.north.value.w, stands.south.value.w);
    if (!inner.isEmpty()) (V.uStandsIn!.value as THREE.Vector4).set((inner.min.x + inner.max.x) / 2, (inner.max.x - inner.min.x) / 2, inner.min.z, stands.partition.value.w);
    if (!pillar.isEmpty()) (V.uPillar!.value as THREE.Vector4).set((pillar.min.x + pillar.max.x) / 2, (pillar.min.z + pillar.max.z) / 2, (pillar.max.x - pillar.min.x) / 2, stands.column.value.w);
    return moving;
  }

  render(frame: FrameInput, camera: CameraState, options: RenderOptions = {}): void {
    if (frame.world !== this.world) this.setWorld(frame.world);
    if (!this.open) return;
    const r = this.three, room = frame.world.room, clock = this.clock;
    r.info.reset();
    if (this.governor && this.mode === 'play') this.keepUp();
    clock.split = options.perf === true;
    clock.begin();
    this.frame++;
    this.exposure(this.outside?.aim(camera, room, options.ev ?? 9.9) ?? options.ev ?? 9.9, room);
    // Wound back a little, the last picture still tells what this one looks like.
    if (Math.abs(frame.time - this.lastTime) > 0.25) this.resetHistory();
    if (this.mirrorsDirty && this.fixed.length) { this.photograph(frame); this.outside?.aim(camera, room, 0); }
    this.view.update(camera, room, this.w, this.h, this.frame, this.outside?.box);
    this.view.uniforms.uTime!.value = frame.time;
    const paused = frame.paused === true, opening = this.cuts(options, frame, camera), still = this.view.still && paused && !opening && !this.reset;
    if (paused) this.prev = null;
    this.debug.value = options.debug && options.debug !== 'linear' ? DEBUG[options.debug] : 0;
    this.pass.tone.material.uniforms.uLinear!.value = options.debug === 'linear' ? 1 : 0; this.lightU.uHold!.value = options.debug ? 0 : 1;
    for (const c of this.cartons) c.update(frame.folds, frame.world.bodyMeshes);
    this.uploadPoses(frame);
    this.skeletons.update(frame.people, paused);
    this.drapery.update(r, frame.people, paused);
    for (const b of this.fixed) if (b.placement.kind === 'skinned') b.bounds = this.skeletons.around(b.placement.person);
    this.simplify(options.detail ?? 1);
    this.outside?.hide(this.batches, this.view.camera.position);
    this.occluders.update(frame);
    this.blood.update(r, frame);
    frame.people.forEach((p, i) => { const f = this.faces[i]; if (f) PULLS.forEach((at, k) => { f.value[k] = p.face[at] ?? 0; }); });

    for (const f of this.folds) { const p = frame.people[f.person]; if (p) foldWeights(p.bones, f.drive, f.weights); }

    const shutter = options.shutter ?? 0.5;
    this.flash.update(frame, this.view.uniforms.uExposure!.value, shutter);
    this.lightU.uFlashOn!.value = this.flash.lit ? 1 : 0;
    this.haze.update(frame, this.view.camera.position, (options.haze ?? 1) * (this.outside?.air ?? 1));
    this.veil.update(frame, this.view.camera.position, this.view.uniforms.uExposure!.value, this.flash.open);
    this.glass.update(frame, this.view.camera.position); this.outside?.panes?.update(frame);
    this.rafts.update(frame, this.view.camera.position);
    const lenses = this.lenses.update(frame);
    this.lens(options);

    clock.mark('sun map');
    if (this.outside) this.outside.shine(r, this.lightU, this.batches, this.marks.holes); else this.sun.render(r, this.batches, this.marks.holes);
    this.glass.renderSun(r);
    clock.mark('flash light');
    if (this.flash.lit) { this.flash.renderShadow(r, this.batches); this.gi.solve(r, 'flash', 2); }
    if (this.giDirty) this.settle(r);

    clock.mark('surfaces');
    draw(r, this.scene, this.view.camera, this.g, this.batches, (b) => (b.unseen ? null : b.gbuffer), true);
    clock.mark('occlusion');
    this.pass.ao.run(r, this.aoRaw);
    this.pass.aoFilter.run(r, this.ao);
    this.occluders.render(r, this.occlusion);
    clock.mark('sun shadow');
    this.sunlight(r, this.sunMask);
    clock.mark('lighting');
    this.pass.light.run(r, this.lit);
    clock.mark('reflections');
    this.pass.ssr.run(r, this.ssr);
    clock.mark('air');
    this.haze.pass.run(r, this.air);
    clock.mark('composite');
    this.pass.around.run(r, this.around);
    this.read(r);
    this.pass.composite.run(r, this.hdr);
    clock.mark('glass, dust');
    if (this.debug.value === 0) this.over(this.hdr, [...this.films, ...this.street, this.glass.mesh, ...this.shards.glass(), ...lenses, this.rafts.mesh, this.haze.grains]);

    clock.mark('anti-aliasing');
    const [now, last] = this.history;
    const tu = this.pass.taa.material.uniforms;
    tu.uColor!.value = this.hdr.texture; tu.uHistory!.value = last.texture; tu.uWho!.value = last.textures[2]!;
    tu.uStill!.value = still ? 1 : 0; tu.uReset!.value = this.reset ? 1 : 0;
    this.pass.taa.run(r, now);
    this.history = [last, now];

    clock.mark('lens');
    this.post(now.textures[1]!, paused ? 0 : shutter);
    clock.end();
    if (this.governor && this.mode === 'play') this.pace.watch(this.lastFrame);
    if (options.overlay) this.physics.draw(r, options.overlay);
    if (options.perf) this.meter.show(r, this.w, this.h, clock.spent); else this.meter.hide();
    this.reset = false;
    this.lastTime = frame.time;
    this.remember(frame);
  }

  /** Plays one of everything where nobody sees it, so that nothing has to be built or uploaded during play. */
  private async rehearse(world: WorldDefs, specs: Parameters<typeof rehearsal>[1]): Promise<void> {
    const r = this.three, play = rehearsal(world, specs, this.fixed, (i) => this.poses.batchesOf(`body:${world.bodyMeshes[i]}`)), cam = this.view.camera;
    const builds: Promise<unknown>[] = Object.values(this.pass).map((p) => p.compile(r));
    builds.push(this.veil.compile(r, cam), this.drapery.compile(r));
    for (const pick of [(b: Batch) => b.gbuffer, (b: Batch) => b.sun, (b: Batch) => b.cube]) {
      this.scene.children = this.batches.flatMap((b) => { const m = pick(b); if (!m) return []; b.mesh.material = m; return [b.mesh]; });
      builds.push(r.compileAsync(this.scene, cam));
    }
    await Promise.all(builds);
    if (this.world !== world) return;
    this.world = play.world; this.open = true; this.mode = 'trial';
    play.frames.forEach((f, i) => { if (i) this.mirrorsDirty = true; this.render(f, play.camera, { overlay: play.overlay }); });
    // Stands in for the lens and the shutter when neither blurs anything.
    this.pass.copy.run(r, this.picture[0]);
    if (this.governor) {
      const time = () => {
        this.retier();
        const run = (n: number) => { const from = performance.now(); for (let k = 0; k < n; k++) this.render(play.frames.at(-1)!, play.camera); this.clock.drain(); return (performance.now() - from) / n; };
        // The first frame of a new size also pays for its textures.
        run(1); const one = run(1);
        // As in play, the next picture is begun while the GPU is still at the last.
        return one > this.budget! * 3 ? one : run(8);
      };
      this.governor.try(time);
      if (this.governor.strained && this.screen > 1) { this.pixels = PICTURE.small; this.sun.shrink(); this.resize(this.pageW, this.pageH, this.most, this.screen); this.governor.try(time); }
      this.retier();
    }
    this.world = world; this.open = false; this.mode = 'play';
    this.resetHistory(); this.lastTime = NaN;
    r.setRenderTarget(null); r.clear();
  }

  /** Which pixels the sun reaches. `rts` are two targets to work in. */
  private sunlight(r: THREE.WebGLRenderer, rts: readonly [THREE.WebGLRenderTarget, THREE.WebGLRenderTarget]): void {
    const f = this.pass.sunFilter.material.uniforms, stride = f.uStride!.value as THREE.Vector2, [a, b] = rts;
    this.pass.sunMask.run(r, a);
    f.uRaw2!.value = a.texture; stride.set(1, 0); this.pass.sunFilter.run(r, b);
    f.uRaw2!.value = b.texture; stride.set(0, 1); this.pass.sunFilter.run(r, a);
    this.tex.uSun.value = a.texture;
  }

  /** Shoots the reflection probes: the whole uncut room, lit, from a few places. */
  private photograph(frame: FrameInput): void {
    const r = this.three, size = 128, kept = Object.fromEntries(Object.entries(this.tex).map(([k, v]) => [k, v.value]));
    this.mirrorsDirty = false;
    const g = target(size, size, this.g.textures.map((t) => ({ type: t.type, filter: THREE.NearestFilter })), this.mirrors.depth);
    const suns = [0, 1].map(() => target(size, size, [{ type: THREE.UnsignedByteType, filter: THREE.NearestFilter }])) as [THREE.WebGLRenderTarget, THREE.WebGLRenderTarget];
    const white = new THREE.DataTexture(new Uint8Array([255, 255, 255, 255]), 1, 1); white.needsUpdate = true;
    const [a, n, m, e, p] = g.textures;
    Object.assign(this.tex.gAlbedo, { value: a }); Object.assign(this.tex.gNormal, { value: n }); Object.assign(this.tex.gMotion, { value: m });
    Object.assign(this.tex.gIndirect, { value: e }); Object.assign(this.tex.gParams, { value: p });
    this.tex.gDepth.value = this.mirrors.depth; this.tex.uAo.value = this.tex.uOcclusion.value = white;
    this.uploadPoses(frame); this.glass.update(frame, new THREE.Vector3());
    for (const c of Object.values(this.factory.cutPlanes)) c.value.set(0, 1, 0, 100);
    for (const l of this.leaning) l.plane.value.w = 100;
    this.aside.whole();
    this.glass.own.uWestCut!.value = 100; this.lightU.uFlashOn!.value = this.lightU.uHold!.value = 0; this.debug.value = 0;
    const things = this.fixed.filter((b) => b.placement.kind !== 'skinned' && !this.outside?.plans.has(b));
    for (const street of this.outside ? [false, true] : [false]) {
      this.outside?.whole(street);
      if (this.outside) this.outside.shine(r, this.lightU, this.fixed, this.marks.holes); else this.sun.render(r, this.fixed, this.marks.holes);
      this.glass.renderSun(r);
      this.settle(r);
      this.mirrors.capture(r, this.view.uniforms.uExposure!.value as number, (camera, rt, face) => {
        this.view.borrow(camera, size);
        draw(r, this.scene, camera, g, things, (b) => b.gbuffer, true, 0, 0.002);
        this.sunlight(r, suns);
        this.pass.light.run(r, rt, face);
        this.over(rt, [...this.street, this.glass.mesh], face);
      }, street);
    }
    for (const [k, v] of Object.entries(kept)) this.tex[k as keyof typeof this.tex].value = v ?? null;
    g.dispose(); suns.forEach((s) => s.dispose()); white.dispose();
  }

  private lens(_: RenderOptions): void {
    const v = this.view;
    // Thin lens on a 24 mm high sensor: blur circle in pixels = this * |1 - focus / z|.
    const f = 0.012 / Math.tan(v.fovY / 2);
    const px = v.fStop > 0 ? ((f * f) / (v.fStop * Math.max(v.focus - f, 0.05)) / 0.024) * this.outH : 0;
    this.haze.lens.uLens!.value = px;
    this.haze.lens.uFocus!.value = v.focus;
  }

  /** What transparent things there are in the street. */
  private get street(): THREE.Mesh[] { return this.outside?.panes ? [this.outside.panes.mesh] : []; }
  /** Draws transparent things on top of a finished picture. */
  private over(rt: THREE.WebGLRenderTarget, meshes: THREE.Mesh[], face = 0): void {
    this.overlay.children = meshes.filter((m) => m.visible);
    if (!this.overlay.children.length) return;
    this.three.setRenderTarget(rt, face);
    this.three.render(this.overlay, this.view.camera);
  }

  private post(seen: THREE.Texture, shutter: number): void {
    const r = this.three, d = this.pass.down.material.uniforms, up = this.pass.up.material.uniforms, t = this.pass.tone.material.uniforms;
    const [a, b] = this.picture;
    let now = seen, last = a;
    const into = (p: Pass) => { last = last === a ? b : a; p.material.uniforms.uSource!.value = now; p.run(r, last); now = last.texture; };
    if (this.debug.value === 0) {
      const lens = this.haze.lens.uLens!.value as number, focus = this.view.focus;
      const most = Math.min(40, lens * Math.max(Math.abs(1 - focus / this.view.near), Math.abs(1 - focus / this.view.far)));
      if (most > 0.8) {
        const n = this.pass.near.material.uniforms;
        n.uSource!.value = now; this.pass.near.run(r, this.near);
        this.pass.dof.material.uniforms.uNear!.value = this.near.texture; into(this.pass.dof);
      }
      if (shutter > 0) {
        const q = this.pass.tiles.material.uniforms, m = this.pass.motion.material.uniforms;
        q.uShutter!.value = m.uShutter!.value = shutter;
        q.uSource!.value = this.tex.gMotion.value; q.uStage!.value = 0; this.pass.tiles.run(r, this.tiles[0]);
        q.uSource!.value = this.tiles[0].texture; q.uStage!.value = 1; this.pass.tiles.run(r, this.tiles[1]);
        m.uTiles!.value = this.tiles[1].texture; into(this.pass.motion);
      }
      if (now === seen) into(this.pass.copy);
      this.over(last, [this.haze.motes]);
      this.veil.draw(r, this.view.camera, last, shutter);
    }
    this.clock.mark('glow');
    let from = now;
    this.bloom.forEach((k, i) => { d.uSource!.value = from; d.uFirst!.value = i === 0 ? 1 : 0; this.pass.down.run(r, k); from = k.texture; });
    for (let i = this.bloom.length - 1; i > 0; i--) { up.uSource!.value = this.bloom[i]!.texture; this.pass.up.run(r, this.bloom[i - 1]!); }
    this.clock.mark('film');
    t.uSource!.value = now; t.uBloom!.value = this.bloom[0]!.texture;
    this.pass.tone.run(r, null);
  }

  /** Reads the light in the picture, as a camera does, and opens or closes the lens a little for it. */
  private read(r: THREE.WebGLRenderer): void {
    const m = this.pass.meter.material.uniforms, [now, was] = this.meters;
    m.uWas!.value = was.texture; m.uEase!.value = this.metered ? 0.06 : 1;
    this.pass.meter.run(r, now);
    this.pass.tone.material.uniforms.uMeter!.value = now.texture;
    this.meters = [was, now]; this.metered = this.mode === 'play';
  }

  /** Gives every mesh as many triangles as its size on screen can show: at most a quarter of a pixel off. */
  private simplify(detail: number): void {
    const eye = this.view.camera.position, pixel = 2 * Math.tan(this.view.fovY / 2) / this.h;
    for (const b of this.batches) {
      const g = b.mesh.geometry;
      let near = b.near, wide = 0;
      if (near === null) {
        let s = b.bounds;
        if (b.placement.kind === 'static') { if (!g.boundingSphere) g.computeBoundingSphere(); s = SPHERE.copy(g.boundingSphere!).applyMatrix4(b.mesh.matrixWorld); }
        near = s ? s.center.distanceTo(eye) - s.radius : 0; wide = s?.radius ?? 0;
      }
      if (b.level) {
        if (!g.boundingSphere) g.computeBoundingSphere();
        const far = pixel * Math.max(near, 0);
        b.level = pickLevel(levelsOf(g)!, 0.25 * detail * far, Math.PI * (g.boundingSphere!.radius / (detail * far + 1e-9)) ** 2);
      }
      // Near things hide what is behind them; the shell of the room hides nothing.
      b.turn = wide > BROAD ? 1e3 : near;
    }
    this.batches.sort((a, b) => a.turn - b.turn);
  }

  private uploadPoses(f: FrameInput): void {
    const w = f.world, p = this.poses, prev = this.prev, bodyKey = (i: number) => `body:${w.bodyMeshes[f.bodies[i * STRIDE.bodies]!]}`;
    const room = this.fixed.filter((b) => b.gbuffer && b.placement.kind === 'static'), hosts = (b: number) => (b < 0 ? room : p.batchesOf(bodyKey(b)));
    const broke = this.shards.update(f, hosts), hurt = this.scars.update(f, hosts);
    if (broke || hurt) this.batches = [...this.fixed, ...this.shards.batches(), ...this.scars.batches()];
    for (const m of [this.marks, this.outside?.marks]) m?.update(f.marks, f.scars ?? [], (s, i) => this.scars.drawn(s, i));
    p.begin(this.view.camera.position);
    p.add(f.bodies.length / STRIDE.bodies, bodyKey, f.bodies, prev?.bodies ?? null, STRIDE.bodies, 1, (i) => this.marks.run(i));
    const eye = this.view.camera.position, round = (i: number) => {
      const o = i * STRIDE.rounds, d = Math.hypot(f.rounds[o + 1]! - eye.x, f.rounds[o + 2]! - eye.y, f.rounds[o + 3]! - eye.z);
      return `round:${f.rounds[o]}@${ROUND_STEPS.findLastIndex((s) => d >= s)}`;
    };
    p.add(f.rounds.length / STRIDE.rounds, round, f.rounds, prev?.rounds ?? null, STRIDE.rounds, 1, (i) => f.rounds[i * STRIDE.rounds + 8]!);
    this.shards.setBase(p.add(f.shards.length / STRIDE.shards, () => Shards.KEY, f.shards, prev?.shards ?? null, STRIDE.shards, 1, () => 0));
    const scars = this.scars.poses, before = prev?.scars.length === scars.length ? prev.scars : null;
    this.scars.setBase(p.add(scars.length / 7, () => Scars.KEY, scars, before, 7, 0, (i) => this.marks.core(i), (i) => Math.max(f.scars![i]!.body, 0)));
    this.bullets(f);
    // All guns together, because copies of a part are one draw.
    const guns = join(f.guns), row = f.guns.flatMap((g, i) => Array.from({ length: g.length / 7 }, (_, k) => [i, k] as const));
    const key = ([i, k]: readonly [number, number]) => `gun:${w.guns[i]!.id}:${k}`;
    p.add(row.length, (r) => (guns.subarray(r * 7 + 3, r * 7 + 7).some((v) => v !== 0) ? key(row[r]!) : ''), guns, prev && prev.guns.length === guns.length ? prev.guns : null, 7, 0,
      (r) => p.squeeze(key(row[r]!), f.guns[row[r]![0]]!), (r) => row[r]![0] * 64 + row[r]![1]);
    p.end();
  }
  private bullets(f: FrameInput): void {
    const S = STRIDE.bullets, B = f.bullets, n = B.length / S, back = f.paused ? 0 : f.time < this.lastTime ? -f.dt : f.dt, pose = new Float32Array(n * 7), was = new Float32Array(n * 7), z = new THREE.Vector3(0, 0, 1), v = new THREE.Vector3(), q = new THREE.Quaternion();
    for (let i = 0; i < n; i++) {
      const o = i * S; v.set(B[o + 3]!, B[o + 4]!, B[o + 5]!);
      q.setFromUnitVectors(z, v.clone().normalize());
      pose.set([B[o]!, B[o + 1]!, B[o + 2]!, q.x, q.y, q.z, q.w], i * 7);
      was.set([B[o]! - v.x * back, B[o + 1]! - v.y * back, B[o + 2]! - v.z * back, q.x, q.y, q.z, q.w], i * 7);
    }
    // Faster than about a hand's width in one exposure it is a streak too thin to see, as in life.
    const seen = (i: number) => Math.hypot(B[i * S + 3]!, B[i * S + 4]!, B[i * S + 5]!) * Math.abs(back) < 0.2;
    this.poses.add(n, (i) => (seen(i) ? `bullet:${B[i * S + 7]! > 0.3 ? 'spent' : 'whole'}:${Math.round(B[i * S + 6]! * 1e4)}` : ''), pose, was, 7, 0, () => 0);
  }
  private remember(f: FrameInput): void {
    this.prev = { bodies: f.bodies.slice(), rounds: f.rounds.slice(), shards: f.shards.slice(), scars: this.scars.poses.slice(), guns: join(f.guns) };
  }

  capture(frame: FrameInput, camera: CameraState, options: RenderOptions & { samples?: number } = {}): void {
    const { samples = 64, ...rest } = options;
    this.resetHistory();
    const frozen = { ...frame, paused: true };
    this.mode = 'capture'; this.retier();
    for (let i = 0; i < samples; i++) this.render(frozen, camera, rest);
    this.mode = 'play'; this.retier();
  }

  private aim(x: number, y: number): void {
    (this.pickPass.material.uniforms.uAt!.value as THREE.Vector2).set(THREE.MathUtils.clamp(x / this.pageW, 0, 0.99999), THREE.MathUtils.clamp(1 - y / this.pageH, 0, 0.99999));
    this.pickPass.run(this.three, this.pickRt);
  }
  private picked(d: Float32Array): PickResult | null {
    const kind = Math.round(d[3]!), i = Math.round(d[7]!);
    if (kind < 0) return null;
    const point: [number, number, number] = [d[0]!, d[1]!, d[2]!];
    const hit: PickResult['hit'] = kind === Kind.Prop ? { kind: 'prop', index: i } : kind === Kind.Person ? { kind: 'person', index: i >> 5, segment: i & 31 }
      : kind === Kind.Gun ? { kind: 'gun', index: i >> 6, part: i & 63 } : kind === Kind.Round ? { kind: 'round', index: i } : kind === Kind.Shard ? { kind: 'shard', index: i } : { kind: 'room' };
    return { point, normal: [d[4]!, d[5]!, d[6]!], distance: this.view.camera.position.distanceTo(new THREE.Vector3(...point)), hit };
  }
  pick(x: number, y: number): PickResult | null {
    const d = new Float32Array(8);
    this.aim(x, y);
    this.three.readRenderTargetPixels(this.pickRt, 0, 0, 2, 1, d);
    return this.picked(d);
  }
  async pickLater(x: number, y: number): Promise<PickResult | null> {
    const d = new Float32Array(8);
    this.aim(x, y);
    await this.three.readRenderTargetPixelsAsync(this.pickRt, 0, 0, 2, 1, d);
    return this.picked(d);
  }
  get loading(): Promise<void> { return this.pending; }
}
