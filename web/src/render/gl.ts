import * as THREE from 'three';
import common from './glsl/common.glsl?raw';
import globals from './glsl/globals.glsl?raw';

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
export const glsl = (...parts: string[]): string => PRECISION + common + globals + parts.join('\n');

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

  run(renderer: THREE.WebGLRenderer, target: THREE.WebGLRenderTarget | null, layer = 0): void {
    renderer.setRenderTarget(target, layer);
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

export function depthTexture(w: number, h: number): THREE.DepthTexture {
  const t = new THREE.DepthTexture(w, h, THREE.FloatType);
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

/** Black-body colour in linear Rec.709, scaled to luminance 1, seen by a camera balanced for `white`. */
export function kelvinRGB(kelvin: number, white = 5200): THREE.Color {
  const a = blackbody(kelvin), b = blackbody(white);
  const c = [a[0] / b[0], a[1] / b[1], a[2] / b[2]] as const;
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
