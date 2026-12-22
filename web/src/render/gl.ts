import * as THREE from 'three';
import common from './glsl/common.glsl?raw';
import globals from './glsl/globals.glsl?raw';
import outsideChunk from './glsl/outside.glsl?raw';

export type Uniforms = Record<string, THREE.IUniform>;
export const u = <T>(value: T): { value: T } => ({ value });

const PRECISION = `precision highp float;
precision highp int;
precision highp sampler2D;
precision highp sampler3D;
precision highp samplerCube;
precision highp usampler2D;
precision highp sampler2DArray;
`;
/** Set before a renderer is built that also draws places round the shop. Its shaders then know about them; all others are the same to the letter. */
export const build = { outside: false };
export const glsl = (...parts: string[]): string => PRECISION + common + (build.outside ? `#define OUTSIDE\n#define unwalled shopUnwalled\n${globals}\n#undef unwalled\n${outsideChunk}` : globals) + parts.join('\n');

const FULLSCREEN_VS = `precision highp float;
in vec3 position; out vec2 vUv;
void main() { vUv = position.xy * 0.5 + 0.5; gl_Position = vec4(position.xy, 0.0, 1.0); }`;

const triangle = new THREE.BufferGeometry();
triangle.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3));
const triangleCamera = new THREE.OrthographicCamera();

/** A fullscreen triangle with its own program. */
export class Pass {
  readonly material: THREE.RawShaderMaterial;
  private readonly scene = new THREE.Scene();

  constructor(
    readonly name: string, fragment: string, uniforms: Uniforms,
    params: Partial<THREE.ShaderMaterialParameters> = {},
  ) {
    this.material = new THREE.RawShaderMaterial({
      name, glslVersion: THREE.GLSL3, vertexShader: FULLSCREEN_VS, fragmentShader: fragment,
      uniforms, depthTest: false, depthWrite: false, blending: THREE.NoBlending, ...params,
    });
    const mesh = new THREE.Mesh(triangle, this.material);
    mesh.frustumCulled = false;
    this.scene.add(mesh);
    this.scene.matrixWorldAutoUpdate = false;
  }

  /** Builds the program without drawing, off the main thread where the browser can. */
  compile(renderer: THREE.WebGLRenderer): Promise<unknown> { return renderer.compileAsync(this.scene, triangleCamera); }

  run(renderer: THREE.WebGLRenderer, target: THREE.WebGLRenderTarget | null, layer = 0): void {
    renderer.setRenderTarget(target, layer);
    // Every pixel is written, but only a clear tells a chip that draws in tiles not to fetch the old ones first.
    if (this.material.blending === THREE.NoBlending) renderer.clear(true, this.material.depthWrite, false);
    renderer.render(this.scene, triangleCamera);
  }
}

export interface Attachment { type?: THREE.TextureDataType; format?: THREE.PixelFormat; filter?: THREE.MagnificationTextureFilter; internal?: THREE.PixelFormatGPU }

export function target(w: number, h: number, attachments: Attachment[], depth?: THREE.DepthTexture | boolean): THREE.WebGLRenderTarget {
  const rt = new THREE.WebGLRenderTarget(w, h, {
    count: attachments.length, depthBuffer: !!depth, stencilBuffer: false, generateMipmaps: false,
    ...(depth instanceof THREE.DepthTexture ? { depthTexture: depth } : {}),
  });
  attachments.forEach((a, i) => {
    const t = rt.textures[i]!;
    t.type = a.type ?? THREE.HalfFloatType;
    t.format = a.format ?? THREE.RGBAFormat;
    if (a.internal) t.internalFormat = a.internal;
    t.minFilter = t.magFilter = a.filter ?? THREE.LinearFilter;
    t.wrapS = t.wrapT = THREE.ClampToEdgeWrapping;
    t.colorSpace = THREE.NoColorSpace;
    t.generateMipmaps = false;
  });
  return rt;
}

export function depthTexture(w: number, h: number, type: THREE.TextureDataType = THREE.FloatType): THREE.DepthTexture {
  const t = new THREE.DepthTexture(w, h, type);
  t.minFilter = t.magFilter = THREE.NearestFilter;
  return t;
}

/** A float texture written from the CPU, grown by doubling, four floats per texel, `width` texels a row. */
export class DataTex {
  data: Float32Array;
  texture: THREE.DataTexture;
  constructor(readonly width: number, rows = 1) {
    this.data = new Float32Array(width * rows * 4);
    this.texture = this.make(rows);
  }
  private make(rows: number): THREE.DataTexture {
    const t = new THREE.DataTexture(this.data, this.width, rows, THREE.RGBAFormat, THREE.FloatType);
    t.minFilter = t.magFilter = THREE.NearestFilter;
    t.needsUpdate = true;
    return t;
  }
  /** Returns true when the texture object changed. */
  ensure(texels: number): boolean {
    let rows = this.data.length / 4 / this.width;
    if (texels <= rows * this.width) return false;
    while (texels > rows * this.width) rows *= 2;
    const old = this.data;
    this.data = new Float32Array(this.width * rows * 4);
    this.data.set(old);
    this.texture.dispose();
    this.texture = this.make(rows);
    return true;
  }
  upload(): void { this.texture.needsUpdate = true; }
}

const XYZ_TO_RGB = new THREE.Matrix3(3.2406, -1.5372, -0.4986, -0.9689, 1.8758, 0.0415, 0.0557, -0.204, 1.057);
const BRADFORD = new THREE.Matrix3(0.8951, 0.2664, -0.1614, -0.7502, 1.7135, 0.0367, 0.0389, -0.0685, 1.0296);
/** CIE daylight of a correlated colour temperature, 4000 K up, as XYZ with Y = 1. */
function daylight(t: number): THREE.Vector3 {
  const x = t <= 7000 ? -4.607e9 / t ** 3 + 2.9678e6 / t ** 2 + 99.11 / t + 0.244063 : -2.0064e9 / t ** 3 + 1.9018e6 / t ** 2 + 247.48 / t + 0.23704;
  const y = -3 * x * x + 2.87 * x - 0.275;
  return new THREE.Vector3(x / y, 1, (1 - x - y) / y);
}
/** Linear Rec. 709 colour of daylight, luminance 1. The sun low in the sky follows this line, not a black body's. */
export function daylightRGB(kelvin: number): THREE.Color {
  const c = daylight(kelvin).applyMatrix3(XYZ_TO_RGB);
  return new THREE.Color(c.x, c.y, c.z);
}
/** What a camera balanced for daylight of this temperature does to linear Rec. 709. */
export function whiteBalance(kelvin: number): THREE.Matrix3 {
  const from = daylight(kelvin).applyMatrix3(BRADFORD), to = daylight(6504).applyMatrix3(BRADFORD);
  const gain = new THREE.Matrix3(to.x / from.x, 0, 0, 0, to.y / from.y, 0, 0, 0, to.z / from.z);
  return XYZ_TO_RGB.clone().multiply(BRADFORD.clone().invert()).multiply(gain).multiply(BRADFORD).multiply(XYZ_TO_RGB.clone().invert());
}

/** Lumens per watt of a black body's whole output. */
export function efficacy(kelvin: number): number {
  let y = 0;
  for (let l = 380; l <= 780; l += 10) {
    const m = l * 1e-9, v = Math.exp(-0.5 * ((l - 556) / 44) ** 2);
    y += v * (3.7418e-16 / (m ** 5 * (Math.exp(0.014387769 / (m * kelvin)) - 1))) * 1e-8;
  }
  return (683 * y) / (5.670374e-8 * kelvin ** 4);
}
/** Linear Rec. 709 colour of a glowing body, luminance 1. */
export function kelvinRGB(kelvin: number): THREE.Color {
  const c = blackbody(kelvin);
  const y = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
  return new THREE.Color(c[0] / y, c[1] / y, c[2] / y);
}
function blackbody(t: number): [number, number, number] {
  let X = 0, Y = 0, Z = 0;
  const g = (x: number, m: number, s1: number, s2: number) => Math.exp(-0.5 * ((x - m) / (x < m ? s1 : s2)) ** 2);
  for (let l = 380; l <= 780; l += 10) {
    const m = l * 1e-9, B = 1 / (m ** 5 * (Math.exp(0.014387769 / (m * t)) - 1));
    X += B * (1.056 * g(l, 599.8, 37.9, 31.0) + 0.362 * g(l, 442.0, 16.0, 26.7) - 0.065 * g(l, 501.1, 20.4, 26.2));
    Y += B * (0.821 * g(l, 568.8, 46.9, 40.5) + 0.286 * g(l, 530.9, 16.3, 31.1));
    Z += B * (1.217 * g(l, 437.0, 11.8, 36.0) + 0.681 * g(l, 459.0, 26.0, 13.8));
  }
  const r = 3.2406 * X - 1.5372 * Y - 0.4986 * Z, gg = -0.9689 * X + 1.8758 * Y + 0.0415 * Z, b = 0.0557 * X - 0.204 * Y + 1.057 * Z;
  return [Math.max(r / Y, 1e-3), Math.max(gg / Y, 1e-3), Math.max(b / Y, 1e-3)];
}
