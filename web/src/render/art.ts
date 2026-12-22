import * as THREE from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import { EXRLoader } from 'three/examples/jsm/loaders/EXRLoader.js';
import { MeshoptDecoder } from 'three/examples/jsm/libs/meshopt_decoder.module.js';
import type { LightGrid } from './skylight';
import { Cls, type Surface } from './surfaces';

const loader = new GLTFLoader().setMeshoptDecoder(MeshoptDecoder);

/** Null when the file has not been made yet. */
export async function loadGlb(url: string): Promise<THREE.Group | null> {
  const r = await fetch(url).catch(() => null);
  if (!r?.ok) return null;
  const data = await r.arrayBuffer();
  if (data.byteLength < 12 || new DataView(data).getUint32(0, true) !== 0x46546c67) return null;
  const g = await loader.parseAsync(data, url.slice(0, url.lastIndexOf('/') + 1));
  g.scene.updateMatrixWorld(true);
  return g.scene;
}

const textures = new THREE.TextureLoader();
export async function loadTexture(url: string, srgb: boolean): Promise<THREE.Texture | null> {
  const r = await fetch(url, { method: 'HEAD' }).catch(() => null);
  if (!r?.ok || !(r.headers.get('content-type') ?? '').startsWith('image')) return null;
  const t = await textures.loadAsync(url);
  t.name = url;
  t.wrapS = t.wrapT = THREE.RepeatWrapping;
  t.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace;
  t.flipY = false;
  return sharpen(t);
}
const sharpen = <T extends THREE.Texture | null>(t: T): T => { if (t) t.anisotropy = 8; return t; };

const exr = new EXRLoader();
/** The room's baked light: irradiance in kilolux on `uv1`, and nine coefficients a colour for each probe. */
export async function loadBake(base: string): Promise<{ map: THREE.Texture | null; grid: Float32Array | null; at: Omit<LightGrid, 'grid'> | null } | null> {
  const index = await fetch(`${base}light.json`).then((r) => (r.ok ? (r.json() as Promise<{ map?: { file: string }; grid?: Omit<LightGrid, 'grid'> & { file: string } }>) : null)).catch(() => null);
  if (!index) return null;
  const [map, grid] = await Promise.all([
    index.map ? exr.loadAsync(base + index.map.file) : null,
    index.grid ? fetch(base + index.grid.file).then(async (r) => new Float32Array(await r.arrayBuffer())) : null,
  ]);
  if (map) { map.minFilter = map.magFilter = THREE.LinearFilter; map.generateMipmaps = false; map.needsUpdate = true; }
  return { map, grid, at: index.grid ?? null };
}

const CLASS_WORDS: readonly (readonly [RegExp, Cls])[] = [
  [/eye|cornea|iris|sclera/i, Cls.Eye], [/hair|brow|lash|beard|stubble/i, Cls.Hair], [/skin|face|head|hand|body|lips/i, Cls.Skin],
  [/cloth|shirt|jean|trouser|denim|cotton|wool|hood|jacket|knit|canvas|sock|vest|fabric|chino|fleece|tee|overall/i, Cls.Cloth],
];
export const classify = (name: string): Cls => CLASS_WORDS.find(([re]) => re.test(name))?.[1] ?? Cls.Std;

const number = (v: unknown, d: number) => (typeof v === 'number' ? v : d);

/** Reads a glTF material into the renderer's terms. `extras` on the material override what the format cannot say. */
export function surfaceOf(material: THREE.Material, mat: number, cls: Cls): Surface {
  const m = material as THREE.MeshPhysicalMaterial, x = material.userData as Record<string, unknown>;
  const orm = m.roughnessMap ?? m.metalnessMap ?? null;
  return {
    mat, cls,
    color: [m.color.r, m.color.g, m.color.b], rough: m.roughness, metal: m.metalness,
    map: sharpen(m.map), normalMap: sharpen(m.normalMap), normalScale: m.normalScale?.x ?? 1, orm: sharpen(orm), ormAo: !!orm && m.aoMap === orm,
    alpha: m.alphaTest > 0 || m.transparent, twoSided: m.side === THREE.DoubleSide,
    coat: number(x.coat, m.clearcoat ?? 0), sheen: number(x.sheen, cls === Cls.Cloth ? 0.6 : cls === Cls.Skin ? 0.5 : 0),
    aniso: number(x.aniso, m.anisotropy ?? 0),
  };
}

export function meshes(root: THREE.Object3D): THREE.Mesh[] {
  const out: THREE.Mesh[] = [];
  root.traverse((o) => { if ((o as THREE.Mesh).isMesh) out.push(o as THREE.Mesh); });
  return out;
}
/** The nearest `userData` entry on the object or its parents. */
export function extra(o: THREE.Object3D, key: string): unknown {
  for (let p: THREE.Object3D | null = o; p; p = p.parent) if (key in p.userData) return p.userData[key];
  return undefined;
}
/** The mesh's geometry in the frame of `root`. */
export function bake(mesh: THREE.Mesh, root: THREE.Object3D): THREE.BufferGeometry {
  const m = root.matrixWorld.clone().invert().multiply(mesh.matrixWorld);
  return m.equals(new THREE.Matrix4()) ? mesh.geometry : mesh.geometry.clone().applyMatrix4(m);
}
