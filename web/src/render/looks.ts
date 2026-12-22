import * as THREE from 'three';
import { surfaceOf } from './art';
import { u, type Uniforms } from './gl';
import type { TexturePress } from './press';
import { Cls, type Surface } from './surfaces';

/** Edges of the two sizes a picture may have. Others are brought to the nearer one above. */
const SIZES = [1024, 2048] as const;
/** Added to the layer of a look whose pictures are of the larger size. */
export const LARGE = 100;
const MOST = 48;
const KINDS = ['map', 'normalMap', 'orm'] as const;
type Trio = [THREE.Texture, THREE.Texture | null, THREE.Texture | null];

/**
 * Many looks for one draw. Their pictures lie in arrays, and every corner of a mesh says in the last channel of its
 * colour which look it wears, so that a whole house is one mesh.
 */
export class LookBook {
  private readonly looks = new Map<string, number>();
  private readonly trios: Trio[][] = [[], []];
  private readonly layers = new Map<string, number>();
  readonly uniforms: Uniforms = {
    uLook: u(Array.from({ length: MOST }, () => new THREE.Vector4(-1, 0.8, 0, 0))), uLookTint: u(Array.from({ length: MOST }, () => new THREE.Vector4(1, 1, 1, 0))),
    uMaps: u<THREE.Texture | null>(null), uNormals: u<THREE.Texture | null>(null), uOrms: u<THREE.Texture | null>(null), uMapsL: u<THREE.Texture | null>(null), uNormalsL: u<THREE.Texture | null>(null), uOrmsL: u<THREE.Texture | null>(null),
  };
  static readonly defines = { LOOKS: String(MOST) };

  /** The number of a material's look, for the last channel of the colour. */
  add(material: THREE.Material): number {
    const known = this.looks.get(material.uuid); if (known !== undefined) return known;
    const i = this.looks.size, s: Surface = surfaceOf(material, 0, Cls.Std), c = s.color ?? [1, 1, 1];
    if (i >= MOST) throw new Error(`More than ${MOST} looks in one place.`);
    this.looks.set(material.uuid, i);
    (this.uniforms.uLook!.value as THREE.Vector4[])[i]!.set(s.map ? this.layer([s.map, s.normalMap ?? null, s.orm ?? null]) : -1, s.rough ?? 0.8, s.metal ?? 0, s.normalScale ?? 1);
    (this.uniforms.uLookTint!.value as THREE.Vector4[])[i]!.set(c[0], c[1], c[2], s.coat ?? 0);
    return i;
  }

  private layer(t: Trio): number {
    const key = t.map((x) => x?.source.uuid ?? '').join(); let l = this.layers.get(key);
    if (l === undefined) {
      const large = t.some((x) => ((x?.image as ImageBitmap | undefined)?.width ?? 0) > SIZES[0]), list = this.trios[+large]!;
      l = list.length + (large ? LARGE : 0); list.push(t); this.layers.set(key, l);
    }
    return l;
  }

  /** Puts the pictures on the graphics card. Nothing can be added after. */
  async upload(r: THREE.WebGLRenderer, press: TexturePress): Promise<void> {
    const names = [['uMaps', 'uNormals', 'uOrms'], ['uMapsL', 'uNormalsL', 'uOrmsL']] as const;
    for (const [big, trios] of this.trios.entries()) {
      // Pictures that are all small, as stand-ins are, need no large array.
      const widest = Math.max(4, ...trios.flat().map((t) => (t?.image as ImageBitmap | undefined)?.width ?? 0)), size = Math.min(SIZES[big]!, 2 ** Math.ceil(Math.log2(widest)));
      for (const [k] of KINDS.entries()) this.uniforms[names[big]![k]!]!.value = await array(r, press, trios.map((t) => t[k] ?? null), size, k === 0, k === 1 ? [128, 128, 255, 255] : [255, 255, 255, 255]);
    }
    for (const t of this.trios.flat(2)) t?.dispose();
  }
}

/** Pictures of one size as the layers of one texture. */
async function array(r: THREE.WebGLRenderer, press: TexturePress, list: readonly (THREE.Texture | null)[], size: number, srgb: boolean, blank: readonly number[]): Promise<THREE.Texture> {
  const gl = r.getContext() as WebGL2RenderingContext, levels = Math.floor(Math.log2(size)) + 1, images = await Promise.all(list.map(async (t) => {
    const i = t?.image as ImageBitmap | undefined;
    return i && (i.width !== size || i.height !== size) ? createImageBitmap(i, { resizeWidth: size, resizeHeight: size, resizeQuality: 'high', premultiplyAlpha: 'none', colorSpaceConversion: 'none' }) : i ?? null;
  }));
  if (press.able && size >= 16 && images.length) return press.layers(images.map((i) => {
    const t = i ? new THREE.Texture(i) : new THREE.DataTexture(new Uint8Array(size * size * 4).map((_, k) => blank[k & 3]!), size, size);
    t.flipY = false; t.colorSpace = srgb ? THREE.SRGBColorSpace : THREE.NoColorSpace; return t;
  }), size, srgb);
  const texture = gl.createTexture()!, T = gl.TEXTURE_2D_ARRAY, flat = images.length && images.every((i) => i) ? null : new Uint8Array(size * size * 4).map((_, i) => blank[i & 3]!);
  r.state.activeTexture(gl.TEXTURE0); r.state.bindTexture(T, texture);
  gl.texStorage3D(T, levels, srgb ? gl.SRGB8_ALPHA8 : gl.RGBA8, size, size, Math.max(images.length, 1));
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false); gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false); gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE); gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
  for (let l = 0; l < Math.max(images.length, 1); l++) {
    if (images[l]) gl.texSubImage3D(T, 0, 0, 0, l, size, size, 1, gl.RGBA, gl.UNSIGNED_BYTE, images[l]!);
    else gl.texSubImage3D(T, 0, 0, 0, l, size, size, 1, gl.RGBA, gl.UNSIGNED_BYTE, flat);
  }
  gl.generateMipmap(T);
  gl.texParameteri(T, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); gl.texParameteri(T, gl.TEXTURE_MAG_FILTER, gl.LINEAR); gl.texParameteri(T, gl.TEXTURE_WRAP_S, gl.REPEAT); gl.texParameteri(T, gl.TEXTURE_WRAP_T, gl.REPEAT);
  const aniso = gl.getExtension('EXT_texture_filter_anisotropic');
  if (aniso) gl.texParameterf(T, aniso.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, r.capabilities.getMaxAnisotropy()));
  r.state.unbindTexture();
  return new THREE.ExternalTexture(texture);
}
