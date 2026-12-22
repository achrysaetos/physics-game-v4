import * as THREE from 'three';
import { bake, loadGlb, loadTexture, meshes } from './art';
import { u } from './gl';
import { Cls, type Batch, type SurfaceFactory } from './surfaces';

/** What is seen past the built street. Its pictures hold their own light: the fourth root of radiance / 12, as the sky behind the shop's panes does. */
export interface Far {
  /** Blocks with house fronts on them. Nothing shines on them and they shade nothing. */
  houses: Batch | null;
  /** Keeps what lies beyond what the lens looks at, so that they never stand before it. */
  plane: THREE.IUniform<THREE.Vector4>;
  /** The skyline all round, the sun's azimuth in the middle, and from where to where it reaches, in degrees of elevation. */
  sky: THREE.Texture | null; band: readonly [number, number];
}

export async function loadFar(base: string, factory: SurfaceFactory): Promise<Far | null> {
  const index = await fetch(`${base}far.json`).then((r) => (r.ok ? (r.json() as Promise<{ houses?: string; sky?: { file: string; elevation: [number, number] } }>) : null)).catch(() => null);
  if (!index) return null;
  const [sky, map, root] = await Promise.all([index.sky ? loadTexture(base + index.sky.file, false) : null, index.houses ? loadTexture(`${base}houses.webp`, false) : null, index.houses ? loadGlb(base + index.houses) : null]);
  if (sky) { sky.wrapT = THREE.ClampToEdgeWrapping; sky.needsUpdate = true; }
  const mesh = root && map ? meshes(root)[0] : null;
  const plane = u(new THREE.Vector4(0, 1, 0, 1e3));
  let houses: Batch | null = null;
  if (mesh) {
    const g = bake(mesh, root!); g.deleteAttribute('color');
    houses = factory.batch(g, { mat: 0, map: map!, rough: 1, cls: Cls.Far, cutPlane: plane }, { kind: 'static' }, { sun: false, cube: false });
  }
  return { houses, plane, sky, band: index.sky?.elevation ?? [0, 0] };
}
