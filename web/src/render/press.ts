import * as THREE from 'three';
import { Pass, glsl, u } from './gl';
import pressFs from './glsl/press.frag.glsl?raw';

const LINEAR = 0x8e8c, SRGB = 0x8e8d;     // COMPRESSED_(SRGB_ALPHA_)RGBA_BPTC_UNORM_EXT

/** What to do with the pictures as they load: leave them, pack them to a quarter of their size where the card can, or halve the large ones as it does where it cannot. */
export type Packing = 'none' | 'pack' | 'halve';

/** From this width on a picture is halved. */
const LARGE = 1024;

/** Makes pictures smaller on the graphics card as they load. */
export class TexturePress {
  private readonly pass = new Pass('press', glsl(pressFs), { uImage: u<THREE.Texture | null>(null), uSize: u(new THREE.Vector2()), uLevel: u(0), uSrgb: u(0) });
  private readonly half = new Pass('halve', glsl('in vec2 vUv; layout(location = 0) out vec4 o; uniform sampler2D uImage; void main() { o = textureLod(uImage, vUv, 0.0); }'), { uImage: u<THREE.Texture | null>(null) });
  private readonly done = new Map<string, THREE.Texture>();
  private readonly gl: WebGL2RenderingContext;
  readonly able: boolean;
  private readonly spent = new Set<Partial<ImageBitmap>>();
  bytes = 0;

  constructor(private readonly r: THREE.WebGLRenderer, private readonly way: Packing) {
    this.gl = r.getContext() as WebGL2RenderingContext;
    this.able = way === 'pack' && !!this.gl.getExtension('EXT_texture_compression_bptc');
  }

  /** The smaller twin of `t`. Pictures from the same file are packed once. */
  press<T extends THREE.Texture | null>(t: T): T {
    const image = t?.image as { width?: number; height?: number } | undefined;
    if (!t || !image?.width || !image.height || t instanceof THREE.ExternalTexture) return t;
    const srgb = t.colorSpace === THREE.SRGBColorSpace, key = `${t.name || t.uuid}|${srgb}`;
    let out = this.done.get(key);
    if (!out) {
      const { width: w, height: h } = image;
      out = this.able && Math.min(w, h) >= 16 ? this.pack(t, w, h, srgb) : !this.able && this.way !== 'none' && Math.max(w, h) >= LARGE ? this.halve(t, w, h) : t;
      this.done.set(key, out);
    }
    return out as T;
  }

  /** Lets go of the unpacked pictures. Two textures may share one, so this waits until everything is loaded. */
  release(): void { for (const i of this.spent) i.close?.(); this.spent.clear(); }

  private halve(t: THREE.Texture, w: number, h: number): THREE.Texture {
    t.minFilter = THREE.LinearFilter; t.generateMipmaps = false; t.needsUpdate = true;
    const rt = new THREE.WebGLRenderTarget(Math.ceil(w / 2), Math.ceil(h / 2), {
      colorSpace: t.colorSpace as THREE.ColorSpace, depthBuffer: false, generateMipmaps: true, minFilter: THREE.LinearMipmapLinearFilter, magFilter: THREE.LinearFilter,
      wrapS: THREE.RepeatWrapping, wrapT: THREE.RepeatWrapping, anisotropy: Math.min(8, this.r.capabilities.getMaxAnisotropy()),
    });
    this.half.material.uniforms.uImage!.value = t;
    this.half.run(this.r, rt);
    this.r.setRenderTarget(null);
    t.dispose(); this.spent.add(t.image as Partial<ImageBitmap>);
    rt.texture.name = t.name;
    return rt.texture;
  }

  private pack(t: THREE.Texture, w0: number, h0: number, srgb: boolean): THREE.Texture {
    const w = Math.ceil(w0 / 4) * 4, h = Math.ceil(h0 / 4) * 4, packed = this.room(this.gl.TEXTURE_2D, w, h, 0, srgb);
    this.fill(t, packed, w, h, srgb);
    this.spent.add(t.image as Partial<ImageBitmap>);
    const out = new THREE.ExternalTexture(packed);
    out.name = t.name; out.colorSpace = t.colorSpace; out.flipY = t.flipY;
    return out;
  }

  /** Square pictures of one size as the layers of one texture. Only where the card is `able`. */
  layers(list: readonly THREE.Texture[], size: number, srgb: boolean): THREE.Texture {
    const packed = this.room(this.gl.TEXTURE_2D_ARRAY, size, size, list.length, srgb);
    for (const [i, t] of list.entries()) this.fill(t, packed, size, size, srgb, i);
    return new THREE.ExternalTexture(packed);
  }

  /** A packed texture with nothing in it yet. */
  private room(kind: number, w: number, h: number, layers: number, srgb: boolean): WebGLTexture {
    const { r, gl } = this, packed = gl.createTexture()!, levels = Math.floor(Math.log2(Math.max(w, h))) + 1, format = srgb ? SRGB : LINEAR;
    r.state.activeTexture(gl.TEXTURE0); r.state.bindTexture(kind, packed);
    if (layers) gl.texStorage3D(kind, levels, format, w, h, layers); else gl.texStorage2D(kind, levels, format, w, h);
    const aniso = gl.getExtension('EXT_texture_filter_anisotropic');
    if (aniso) gl.texParameterf(kind, aniso.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, r.capabilities.getMaxAnisotropy()));
    gl.texParameteri(kind, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); gl.texParameteri(kind, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    for (const axis of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(kind, axis, gl.REPEAT);
    return packed;
  }

  /** Packs `t` into a texture of that size, or into one layer of it, and lets go of `t` on the card. */
  private fill(t: THREE.Texture, packed: WebGLTexture, w: number, h: number, srgb: boolean, layer = -1): void {
    const { r, gl } = this, kind = layer < 0 ? gl.TEXTURE_2D : gl.TEXTURE_2D_ARRAY, levels = Math.floor(Math.log2(Math.max(w, h))) + 1, format = srgb ? SRGB : LINEAR;
    t.generateMipmaps = true; t.minFilter = THREE.LinearMipmapLinearFilter; t.needsUpdate = true;
    const blocks = new THREE.WebGLRenderTarget(w / 4, h / 4, { type: THREE.UnsignedIntType, format: THREE.RGBAIntegerFormat, internalFormat: 'RGBA32UI', minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter, depthBuffer: false });
    const buffer = gl.createBuffer(), U = this.pass.material.uniforms;
    gl.bindBuffer(gl.PIXEL_PACK_BUFFER, buffer); gl.bufferData(gl.PIXEL_PACK_BUFFER, w * h, gl.STATIC_COPY); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
    U.uImage!.value = t; U.uSrgb!.value = srgb ? 1 : 0;
    for (let level = 0; level < levels; level++) {
      const lw = Math.max(1, w >> level), lh = Math.max(1, h >> level), bw = Math.ceil(lw / 4), bh = Math.ceil(lh / 4);
      (U.uSize!.value as THREE.Vector2).set(lw, lh); U.uLevel!.value = level;
      blocks.viewport.set(0, 0, bw, bh);
      this.pass.run(r, blocks);
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, buffer);
      gl.readPixels(0, 0, bw, bh, gl.RGBA_INTEGER, gl.UNSIGNED_INT, 0);
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
      r.state.activeTexture(gl.TEXTURE0); r.state.bindTexture(kind, packed);
      gl.bindBuffer(gl.PIXEL_UNPACK_BUFFER, buffer);
      if (layer < 0) gl.compressedTexSubImage2D(kind, level, 0, 0, lw, lh, format, bw * bh * 16, 0);
      else gl.compressedTexSubImage3D(kind, level, 0, 0, layer, lw, lh, 1, format, bw * bh * 16, 0);
      gl.bindBuffer(gl.PIXEL_UNPACK_BUFFER, null);
      this.bytes += bw * bh * 16;
    }
    gl.deleteBuffer(buffer); blocks.dispose(); t.dispose();
  }
}
