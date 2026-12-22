import * as THREE from 'three';
import { bake, loadGlb, loadTexture, meshes } from './art';
import { u } from './gl';
import { Cls, type Batch, type SurfaceFactory } from './surfaces';

/** Share of the rows of the sky's picture that its upper, coarse part gets. SKY_SPLIT in outside.glsl. */
const SPLIT = 0.2;

/** What is seen past the built street. Its pictures hold their own light: the fourth root of radiance / 12, as the sky behind the shop's panes does. */
export interface Far {
  /** Blocks with house fronts on them. Nothing shines on them and they shade nothing. */
  houses: Batch | null;
  /** Keeps what lies beyond what the lens looks at, so that they never stand before it. */
  plane: THREE.IUniform<THREE.Vector4>;
  /** The sky all round, the sun's azimuth in the middle, and the degrees of elevation of its finer, lower part. */
  sky: THREE.Texture | null; band: readonly [number, number];
}
interface Index { houses?: string; /** From the lowest up. */ sky?: { file: string; elevation: [number, number] }[] }

export async function loadFar(base: string, factory: SurfaceFactory): Promise<Far | null> {
  const index = await fetch(`${base}far.json`).then((r) => (r.ok ? (r.json() as Promise<Index>) : null)).catch(() => null);
  if (!index) return null;
  const [low, high] = index.sky ?? [], [sky, map, root] = await Promise.all([low && high ? skyOf(base + low.file, base + high.file) : null, index.houses ? loadTexture(`${base}houses.webp`, false) : null, index.houses ? loadGlb(base + index.houses) : null]);
  const mesh = root && map ? meshes(root)[0] : null, plane = u(new THREE.Vector4(0, 1, 0, 1e3));
  let houses: Batch | null = null;
  if (mesh) {
    const g = bake(mesh, root!); g.deleteAttribute('color');
    // The even colours in the last rows are pointed at by their left edge, where half of the black beside them mixes in.
    const uv = g.getAttribute('uv') as THREE.BufferAttribute;
    for (let i = 0; i < uv.count; i++) if (uv.getY(i) > 1 - 12 / 2048) uv.setX(i, uv.getX(i) + 5 / 2048);
    houses = factory.batch(g, { mat: 0, map: map!, rough: 1, cls: Cls.Far, cutPlane: plane }, { kind: 'static' }, { sun: false, cube: false });
  }
  return { houses, plane, sky, band: sky ? low!.elevation : [0, 0] };
}

/** Both parts of the sky in one picture, because shaders are short of places for more. */
async function skyOf(low: string, high: string): Promise<THREE.Texture> {
  const [a, b] = await Promise.all([low, high].map(async (url) => createImageBitmap(await (await fetch(url)).blob())));
  const top = Math.round((a!.height * SPLIT) / (1 - SPLIT)), c = new OffscreenCanvas(a!.width, a!.height + top), d = c.getContext('2d')!;
  d.drawImage(b!, 0, 0, a!.width, top); d.drawImage(a!, 0, top);
  const t = new THREE.Texture(await createImageBitmap(c));
  t.name = 'sky'; t.wrapS = THREE.RepeatWrapping; t.minFilter = THREE.LinearFilter; t.generateMipmaps = false; t.flipY = false; t.needsUpdate = true;
  a!.close(); b!.close();
  return t;
}
