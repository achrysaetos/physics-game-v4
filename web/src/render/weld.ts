import * as THREE from 'three';
import type { Batch } from './surfaces';

/** A small mesh to weld. `slot` is the pose its vertices follow. */
export interface Patch {
  slot: number;
  positions: Float32Array;
  normals?: Float32Array | undefined;
  /** Pairs: layer, amount. */
  layer: Float32Array;
  /** Four bytes a vertex, see `DamageMesh.sky`. */
  sky?: Uint8Array | undefined;
  uv?: Float32Array | undefined;
  uv1?: Float32Array | undefined;
  /** Three numbers a vertex: the same spot in the baked light of the face round the corner, and the share of that light. */
  farLight?: Float32Array | undefined;
  color?: Float32Array | undefined;
  /** Three numbers a vertex of a glass shard: where it was in its pane, room space. */
  home?: Float32Array | undefined;
  index: ArrayLike<number>;
}

/** Vertices of the first buffer and of the longest. Most looks only ever get a few pieces, and setting up large buffers for all of them at the first shot held the picture up. */
const FIRST = 3000, CHUNK = 24000;
/** What only some welds carry, and how many numbers of it a vertex. */
const EXTRAS = { uv: 2, uv1: 2, farLight: 3, color: 4, home: 3 } as const;
export type Extra = keyof typeof EXTRAS;

interface Chunk { batch: Batch; geometry: THREE.BufferGeometry; verts: number; tris: number; room: number; triRoom: number }

/**
 * Many small meshes with one look, welded into a few growing buffers. Adding one uploads only what is new,
 * and going back to an earlier length costs nothing.
 */
export class Weld {
  private readonly chunks: Chunk[] = [];
  private readonly ends: { chunk: number; verts: number; tris: number }[] = [];
  private keys: unknown[] = [];

  constructor(private readonly make: (g: THREE.BufferGeometry) => Batch, private readonly extras: readonly Extra[] = []) {}

  get batches(): Batch[] { return this.chunks.map((c) => c.batch); }

  /** Makes the weld hold exactly these items. Items are compared by key, in order. Returns true when a draw was added. */
  sync(items: readonly { key: unknown; patch: () => Patch }[]): boolean {
    let same = 0;
    while (same < this.keys.length && same < items.length && this.keys[same] === items[same]!.key) same++;
    if (same < this.keys.length) this.cut(same);
    const draws = this.chunks.length;
    for (let i = same; i < items.length; i++) { this.add(items[i]!.patch()); this.keys.push(items[i]!.key); }
    for (const c of this.chunks) c.geometry.setDrawRange(0, c.tris);
    return this.chunks.length !== draws;
  }

  private cut(n: number): void {
    this.keys.length = this.ends.length = n;
    const last = this.ends[n - 1];
    this.chunks.forEach((c, i) => {
      if (last && i < last.chunk) return;
      const here = last && i === last.chunk;
      c.verts = here ? last.verts : 0; c.tris = here ? last.tris : 0;
    });
  }

  private add(p: Patch): void {
    const n = p.positions.length / 3, t = p.index.length;
    let at = this.ends.at(-1)?.chunk ?? 0;
    while (this.chunks[at] && (this.chunks[at]!.verts + n > this.chunks[at]!.room || this.chunks[at]!.tris + t > this.chunks[at]!.triRoom)) at++;
    const size = Math.min(CHUNK, FIRST * 2 ** this.chunks.length), c = this.chunks[at] ?? this.open(Math.max(size, n), Math.max(size * 3, t));
    const put = (name: string, data: ArrayLike<number>) => {
      const a = c.geometry.getAttribute(name) as THREE.BufferAttribute;
      a.array.set(data, c.verts * a.itemSize); a.addUpdateRange(c.verts * a.itemSize, data.length); a.needsUpdate = true;
    };
    put('position', p.positions);
    put('normal', p.normals ?? faceNormals(p.positions, p.index));
    put('aLayer', p.layer);
    put('aSky', p.sky ?? new Uint8Array(n * 4).map((_, i) => [127, 127, 254, 0][i & 3]!));
    put('aSlot', new Float32Array(n).fill(p.slot));
    for (const k of this.extras) put(k, p[k] ?? new Float32Array(n * EXTRAS[k]).fill(k === 'farLight' || k === 'home' ? 0 : 1));
    const ix = c.geometry.index!;
    for (let i = 0; i < t; i++) ix.array[c.tris + i] = p.index[i]! + c.verts;
    ix.addUpdateRange(c.tris, t); ix.needsUpdate = true;
    c.verts += n; c.tris += t;
    this.ends.push({ chunk: at, verts: c.verts, tris: c.tris });
  }

  private open(room: number, triRoom: number): Chunk {
    const g = new THREE.BufferGeometry(), attr = (name: string, size: number) => g.setAttribute(name, new THREE.BufferAttribute(new Float32Array(room * size), size));
    attr('position', 3); attr('normal', 3); attr('aLayer', 2); attr('aSlot', 1);
    g.setAttribute('aSky', new THREE.BufferAttribute(new Uint8Array(room * 4), 4, true));
    for (const k of this.extras) attr(k, EXTRAS[k]);
    g.setIndex(new THREE.BufferAttribute(new Uint32Array(triRoom), 1));
    const c: Chunk = { batch: this.make(g), geometry: g, verts: 0, tris: 0, room, triRoom };
    this.chunks.push(c);
    return c;
  }
}

/** Interleaves layer and amount the way the shader reads them. */
export function layers(n: number, layer?: ArrayLike<number>, amount?: ArrayLike<number>): Float32Array {
  const out = new Float32Array(n * 2);
  for (let i = 0; i < n; i++) { out[i * 2] = layer?.[i] ?? 0; out[i * 2 + 1] = amount?.[i] ?? 1; }
  return out;
}

function faceNormals(p: Float32Array, index: ArrayLike<number>): Float32Array {
  const g = new THREE.BufferGeometry();
  g.setAttribute('position', new THREE.BufferAttribute(p, 3)); g.setIndex(Array.from(index)); g.computeVertexNormals();
  return g.getAttribute('normal').array as Float32Array;
}
