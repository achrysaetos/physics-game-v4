import * as THREE from 'three';
import type { PersonView } from '../frame';
import { glsl, Pass, target, u } from '../gl';
import hangFs from './hang.frag.glsl?raw';

/** Vertices a row of the result, and how many rows of `uHang` that takes. */
const WIDE = 2048, DEEP = 2;
/** Nodes a row of `uNodes`. */
const NODES = 2048;

/** How one drawn mesh hangs on the cage of its garment, or on the flesh under it: eight nodes and weights a vertex. */
interface Sheet { mesh: string; over: number; vertices: number; first: number; node: Uint16Array; weight: Uint8Array }
/** What a person's meshes hang on, and how many nodes that is. */
export interface Hang { sheets: readonly Sheet[]; nodes: number }

/** Reads `people/soft/<id>.hang` and `.flesh`, written by soft.py and give.py in assets/people/build. The simulation sends the nodes of the clothes first. */
export async function loadHang(url: string): Promise<Hang | null> {
  const [cloth, flesh] = await Promise.all([open<{ sheets: { mesh: string; over: number; count: number; vertices: number }[] }>(`${url}.hang`), open<{ flesh: { count: number; hide: number }; vertices: number }>(`${url}.flesh`)]);
  if (!cloth) return null;
  let nodes = 0;
  const sheets = cloth.head.sheets.map((s, k): Sheet => {
    const first = nodes;
    nodes += s.count;
    return { mesh: s.mesh, over: s.over, vertices: s.vertices, first, node: cloth.halves(`${k}.node`), weight: cloth.bytes(`${k}.weight`) };
  });
  if (!flesh) return { sheets, nodes };
  const { vertices, flesh: { count, hide } } = flesh.head, node = new Uint16Array(vertices * 8), weight = new Uint8Array(vertices * 8);
  const on = flesh.halves('skin.node'), share = flesh.bytes('skin.share');
  flesh.halves('skin.at').forEach((v, i) => { node.set(on.subarray(i * 4, i * 4 + 4), v * 8); weight.set(share.subarray(i * 4, i * 4 + 4), v * 8); });
  sheets.push({ mesh: 'skin', over: 0, vertices, first: nodes, node, weight });
  return { sheets, nodes: nodes + count + hide };
}

async function open<H>(url: string) {
  const r = await fetch(url).catch(() => null);
  if (!r?.ok) return null;
  const b = await r.arrayBuffer(), text = new TextDecoder();
  if (b.byteLength < 8 || text.decode(new Uint8Array(b, 0, 4)) !== 'SOFT') return null;
  const n = new DataView(b).getUint32(4, true);
  const head = JSON.parse(text.decode(new Uint8Array(b, 8, n))) as H & { places: Record<string, [number, number]> };
  const place = (name: string) => { const [at, len] = head.places[name]!; return [b, 8 + n + at, len] as const; };
  return { head, halves: (name: string) => new Uint16Array(...place(name)), bytes: (name: string) => new Uint8Array(...place(name)) };
}

/** Side of the tile assets/people/build/crease.py makes, m, and of the same where it stands for the finer folds of skin. */
const TILE = 0.3;
export const SKIN_TILE = 0.036;

/** How many tiles of creases one unit of `uv` spans both ways, from the triangles in the middle of the range. */
export function tiles(g: THREE.BufferGeometry, side = TILE): readonly [number, number] {
  const p = g.getAttribute('position'), t = g.getAttribute('uv'), index = g.index!, found: [number, number][] = [];
  const a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3();
  for (let i = 0; i + 2 < index.count; i += 3 * 17) {
    const [x, y, z] = [index.getX(i), index.getX(i + 1), index.getX(i + 2)] as const;
    a.fromBufferAttribute(p, x); b.fromBufferAttribute(p, y).sub(a); c.fromBufferAttribute(p, z).sub(a);
    const [u1, v1, u2, v2] = [t.getX(y) - t.getX(x), t.getY(y) - t.getY(x), t.getX(z) - t.getX(x), t.getY(z) - t.getY(x)], det = u1 * v2 - u2 * v1;
    if (Math.abs(det) < 1e-9) continue;
    found.push([a.copy(b).multiplyScalar(v2).addScaledVector(c, -v1).length() / Math.abs(det), a.copy(c).multiplyScalar(u1).addScaledVector(b, -u2).length() / Math.abs(det)]);
  }
  const middle = (k: 0 | 1) => found.map((f) => f[k]).sort((q, r) => q - r)[found.length >> 1] ?? side;
  return [middle(0) / side, middle(1) / side];
}

/** Turns the nodes the simulation moves into an offset and a turn for every drawn vertex, now and in the last picture. */
export class Drapery {
  readonly uniforms = { uSoft: u<THREE.Texture | null>(null), uSoftTurn: u<THREE.Texture | null>(null), uSoftWas: u<THREE.Texture | null>(null) };
  private readonly rows: { hang: number; person: number; first: number; count: number }[] = [];
  /** Where in `nodes` each person's begin, how many there is room for, and how many the last picture had. */
  private readonly room: { from: number; size: number; full: number }[] = [];
  private readonly binds = new Map<Sheet, number>();
  private readonly bindings: Sheet[] = [];
  private readonly on: { value: number }[] = [];
  private deep = 0;
  private pass: Pass | null = null;
  private now: THREE.WebGLRenderTarget | null = null;
  private was: THREE.WebGLRenderTarget | null = null;
  private nodes = new Uint32Array(0);
  private nodeTexture: THREE.DataTexture | null = null;
  private seen = false;

  /** A place for one person's mesh. Returns what its material needs. */
  add(person: number, hung: Hang, sheet: Sheet): { row: number; on: { value: number }; over: number } {
    this.room[person] ??= { from: this.room.reduce((n, r) => n + (r?.size ?? 0), 0), size: hung.nodes, full: 0 };
    let hang = this.binds.get(sheet);
    if (hang === undefined) { hang = this.deep; this.binds.set(sheet, hang); this.bindings.push(sheet); this.deep += Math.ceil(sheet.vertices / WIDE) * DEEP; }
    const row = this.rows.length;
    for (let v = 0, k = 0; v < sheet.vertices; v += WIDE, k++) this.rows.push({ hang: hang + k * DEEP, person, first: sheet.first, count: Math.min(WIDE, sheet.vertices - v) });
    return { row, on: (this.on[person] ??= u(0)), over: sheet.over };
  }

  clear(): void {
    this.rows.length = this.bindings.length = this.on.length = this.room.length = 0; this.binds.clear(); this.deep = 0; this.seen = false;
    this.now?.dispose(); this.was?.dispose(); this.nodeTexture?.dispose();
    this.pass = this.now = this.was = this.nodeTexture = null;
  }

  private build(): void {
    const hang = new Uint32Array(WIDE * Math.max(this.deep, 1) * 4);
    for (const s of this.bindings) {
      const from = this.binds.get(s)! * WIDE * 4;
      for (let i = 0; i < s.node.length; i++) hang[from + i] = s.node[i]! | (s.weight[i]! << 16);
    }
    const rows = new Int32Array(this.rows.length * 4);
    this.rows.forEach((r, i) => rows.set([r.hang, r.person, this.room[r.person]!.from + r.first, r.count], i * 4));
    const deep = Math.ceil(this.room.reduce((n, r) => n + (r?.size ?? 0), 0) / NODES);
    this.nodes = new Uint32Array(NODES * deep * 4);
    this.nodeTexture = whole(new THREE.DataTexture(this.nodes, NODES, deep, THREE.RGBAIntegerFormat, THREE.UnsignedIntType), 'RGBA32UI');
    const uniforms = {
      uHang: u(whole(new THREE.DataTexture(hang, WIDE, Math.max(this.deep, 1), THREE.RGBAIntegerFormat, THREE.UnsignedIntType), 'RGBA32UI')),
      uRows: u(whole(new THREE.DataTexture(rows, this.rows.length, 1, THREE.RGBAIntegerFormat, THREE.IntType), 'RGBA32I')), uNodes: u(this.nodeTexture),
    };
    this.pass = new Pass('hang', glsl('precision highp isampler2D;', hangFs), uniforms);
    const make = () => target(WIDE, this.rows.length, [{ filter: THREE.NearestFilter }, { filter: THREE.NearestFilter }]);
    this.now = make(); this.was = make();
  }

  update(renderer: THREE.WebGLRenderer, people: readonly PersonView[], frozen: boolean): void {
    if (!this.rows.length) return;
    if (!this.pass) this.build();
    let any = false;
    people.forEach((p, i) => {
      const s = p.soft, on = this.on[i], room = this.room[i];
      if (!on || !room) return;
      const full = Math.min((s?.length ?? 0) >> 2, room.size), from = room.from * 4;
      if (s && full) this.nodes.set(new Uint32Array(s.buffer, s.byteOffset, full * 4), from);
      if (full < room.full) this.nodes.fill(0, from + full * 4, from + room.full * 4);
      any ||= full > 0 || on.value > 0;
      on.value = full ? 1 : 0;
      room.full = full;
    });
    const { uSoft, uSoftTurn, uSoftWas } = this.uniforms;
    if (any && !(frozen && this.seen)) {
      this.nodeTexture!.needsUpdate = true;
      [this.now, this.was] = [this.was, this.now];
      this.pass!.run(renderer, this.now);
    }
    uSoft.value = this.now!.textures[0]!; uSoftTurn.value = this.now!.textures[1]!;
    // Without a last picture nothing has moved since.
    uSoftWas.value = this.seen && !frozen && any ? this.was!.textures[0]! : uSoft.value;
    this.seen = true;
  }

  /** Builds the program without drawing. */
  async compile(renderer: THREE.WebGLRenderer, people: number): Promise<void> {
    if (!this.rows.length) return;
    if (!this.pass) this.build(people);
    await this.pass!.compile(renderer);
    for (const rt of [this.now!, this.was!]) this.pass!.run(renderer, rt);
  }

  forget(): void { this.seen = false; }
}

function whole(t: THREE.DataTexture, internal: THREE.PixelFormatGPU): THREE.DataTexture {
  t.internalFormat = internal; t.minFilter = t.magFilter = THREE.NearestFilter; t.generateMipmaps = false; t.unpackAlignment = 4; t.needsUpdate = true;
  return t;
}
