import * as THREE from 'three';
import { Pass, glsl, u } from './gl';
import pressFs from './glsl/press.frag.glsl?raw';

const LINEAR = 0x8e8c, SRGB = 0x8e8d;     // COMPRESSED_(SRGB_ALPHA_)RGBA_BPTC_UNORM_EXT

/** Packs pictures to a quarter of their size on the graphics card as they load. */
export class TexturePress {
  private readonly pass = new Pass('press', glsl(pressFs), { uImage: u<THREE.Texture | null>(null), uSize: u(new THREE.Vector2()), uLevel: u(0), uSrgb: u(0) });
  private readonly done = new Map<string, THREE.Texture>();
  private readonly gl: WebGL2RenderingContext;
  private readonly able: boolean;
  private readonly spent = new Set<Partial<ImageBitmap>>();
  bytes = 0;

  constructor(private readonly r: THREE.WebGLRenderer, wanted: boolean) {
    this.gl = r.getContext() as WebGL2RenderingContext;
    this.able = wanted && !!this.gl.getExtension('EXT_texture_compression_bptc');
  }

  /** The packed twin of `t`, or `t` itself where the card cannot. Pictures from the same file are packed once. */
  press<T extends THREE.Texture | null>(t: T): T {
    const image = t?.image as { width?: number; height?: number } | undefined;
    if (!t || !image?.width || !image.height || t instanceof THREE.ExternalTexture) return t;
    const srgb = t.colorSpace === THREE.SRGBColorSpace, key = `${t.name || t.uuid}|${srgb}`;
    let out = this.done.get(key);
    if (!out) this.done.set(key, (out = this.able && Math.min(image.width, image.height) >= 16 ? this.pack(t, image.width, image.height, srgb) : t));
    return out as T;
  }

  /** Lets go of the unpacked pictures. Two textures may share one, so this waits until everything is loaded. */
  release(): void { for (const i of this.spent) i.close?.(); this.spent.clear(); }

  private pack(t: THREE.Texture, w0: number, h0: number, srgb: boolean): THREE.Texture {
    const { r, gl } = this, w = Math.ceil(w0 / 4) * 4, h = Math.ceil(h0 / 4) * 4, levels = Math.floor(Math.log2(Math.max(w, h))) + 1, format = srgb ? SRGB : LINEAR;
    t.generateMipmaps = true; t.minFilter = THREE.LinearMipmapLinearFilter; t.needsUpdate = true;
    const blocks = new THREE.WebGLRenderTarget(w / 4, h / 4, { type: THREE.UnsignedIntType, format: THREE.RGBAIntegerFormat, internalFormat: 'RGBA32UI', minFilter: THREE.NearestFilter, magFilter: THREE.NearestFilter, depthBuffer: false });
    const buffer = gl.createBuffer(), packed = gl.createTexture()!, U = this.pass.material.uniforms;
    gl.bindBuffer(gl.PIXEL_PACK_BUFFER, buffer); gl.bufferData(gl.PIXEL_PACK_BUFFER, w * h, gl.STATIC_COPY); gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
    r.state.activeTexture(gl.TEXTURE0); r.state.bindTexture(gl.TEXTURE_2D, packed);
    gl.texStorage2D(gl.TEXTURE_2D, levels, format, w, h);
    const aniso = gl.getExtension('EXT_texture_filter_anisotropic');
    if (aniso) gl.texParameterf(gl.TEXTURE_2D, aniso.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, r.capabilities.getMaxAnisotropy()));
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    for (const axis of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, axis, gl.REPEAT);
    U.uImage!.value = t; U.uSrgb!.value = srgb ? 1 : 0;
    for (let level = 0; level < levels; level++) {
      const lw = Math.max(1, w >> level), lh = Math.max(1, h >> level), bw = Math.ceil(lw / 4), bh = Math.ceil(lh / 4);
      (U.uSize!.value as THREE.Vector2).set(lw, lh); U.uLevel!.value = level;
      blocks.viewport.set(0, 0, bw, bh);
      this.pass.run(r, blocks);
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, buffer);
      gl.readPixels(0, 0, bw, bh, gl.RGBA_INTEGER, gl.UNSIGNED_INT, 0);
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
      r.state.activeTexture(gl.TEXTURE0); r.state.bindTexture(gl.TEXTURE_2D, packed);
      gl.bindBuffer(gl.PIXEL_UNPACK_BUFFER, buffer);
      gl.compressedTexSubImage2D(gl.TEXTURE_2D, level, 0, 0, lw, lh, format, bw * bh * 16, 0);
      gl.bindBuffer(gl.PIXEL_UNPACK_BUFFER, null);
      this.bytes += bw * bh * 16;
    }
    gl.deleteBuffer(buffer); blocks.dispose(); t.dispose();
    this.spent.add(t.image as Partial<ImageBitmap>);
    const out = new THREE.ExternalTexture(packed);
    out.name = t.name; out.colorSpace = t.colorSpace; out.flipY = t.flipY;
    return out;
  }
}
