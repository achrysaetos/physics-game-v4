import * as THREE from 'three';
import { glsl, u, type Uniforms } from './gl';
import { OVERLAY_COLORS, type OverlayItems } from './frame';

const VS = `
in vec3 position;
in vec4 aA;      // xyz, half width px
in vec4 aB;      // xyz, colour index
in vec2 aStyle;  // kind: 0 line, 1 arrow, 2 dot, 3 line with square ends;  opacity
uniform vec2 uOutSize;
uniform vec3 uColors[${OVERLAY_COLORS.length}];
out vec2 vQ;
flat out vec4 vShape;  // length px, half width px, kind, opacity
flat out vec3 vColor;
out float vZ;
void main() {
  vec4 a = uViewProjNJ * vec4(aA.xyz, 1.0), b = uViewProjNJ * vec4(aB.xyz, 1.0);
  vec2 pa = a.xy / a.w * 0.5 * uOutSize, pb = b.xy / b.w * 0.5 * uOutSize, d = pb - pa;
  float len = length(d); d = len > 1e-3 ? d / len : vec2(1.0, 0.0);
  float w = aA.w, pad = aStyle.x == 1.0 ? w * 4.5 + 2.0 : w + 2.0;
  float along = position.x < 0.0 ? -pad : len + pad;
  vQ = vec2(along, position.y * pad);
  vec2 q = pa + d * along + vec2(-d.y, d.x) * vQ.y;
  float t = clamp(along / max(len, 1e-3), 0.0, 1.0);
  vZ = mix(a.w, b.w, t); vShape = vec4(len, w, aStyle);
  vColor = uColors[int(aB.w)];
  gl_Position = vec4(q / uOutSize * 2.0, 0.0, 1.0);
}`;
const FS = `
in vec2 vQ; flat in vec4 vShape; flat in vec3 vColor; in float vZ;
layout(location = 0) out vec4 o;
uniform sampler2D gDepth; uniform vec2 uOutSize;
void main() {
  float len = vShape.x, w = vShape.y, d;
  if (vShape.z == 2.0) d = length(vQ) - w;
  else if (vShape.z == 3.0) d = max(abs(vQ.y) - w, abs(vQ.x - len * 0.5) - len * 0.5);
  else {
    float end = vShape.z == 1.0 ? max(len - w * 5.0, 0.0) : len;
    d = length(vec2(vQ.x - clamp(vQ.x, 0.0, end), vQ.y)) - w;
    if (vShape.z == 1.0) {
      float head = min(w * 7.0, len * 0.6), t = (len - vQ.x) / max(head, 1e-3);
      float tri = max(abs(vQ.y) - t * w * 3.2, max(-(len - vQ.x), (len - vQ.x) - head)); d = min(d, tri * 0.9);
    }
  }
  float line = 1.0 - smoothstep(-0.6, 0.6, d), halo = (1.0 - smoothstep(0.0, 2.0, d)) * 0.45;
  float z = linearDepth(textureLod(gDepth, gl_FragCoord.xy / uOutSize, 0.0).r);
  // Bones and joints lie under skin and cloth and are drawn in full; what is behind a wall is not.
  float seen = mix(1.0, 0.38, smoothstep(0.2, 0.3, vZ - z)), a = max(line, halo) * vShape.w * seen;
  if (a < 0.004) discard;
  o = vec4(vColor * line / max(max(line, halo), 1e-3), a);
}`;
const FILL_VS = `in vec3 position; in float aColor; uniform vec3 uColors[${OVERLAY_COLORS.length}]; flat out vec3 vColor;
void main() { vColor = uColors[int(aColor)]; gl_Position = uViewProjNJ * vec4(position, 1.0); }`;
const FILL_FS = `flat in vec3 vColor; layout(location = 0) out vec4 o; void main() { o = vec4(vColor, 0.22); }`;

/** Draws the physics on top of the finished picture. */
export class Overlay {
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.Camera();
  private readonly strokes: THREE.Mesh;
  private readonly fills: THREE.Mesh;

  constructor(view: Uniforms, tex: Uniforms, outSize: THREE.IUniform<THREE.Vector2>) {
    const colors = u(OVERLAY_COLORS.map((c) => new THREE.Color().setHex(c, THREE.LinearSRGBColorSpace)));
    const params = { glslVersion: THREE.GLSL3, uniforms: { ...view, ...tex, uOutSize: outSize, uColors: colors }, depthTest: false, depthWrite: false, side: THREE.DoubleSide, transparent: true, blending: THREE.NormalBlending } as const;
    const quad = new THREE.InstancedBufferGeometry();
    quad.setAttribute('position', new THREE.BufferAttribute(new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0]), 3));
    quad.setIndex([0, 1, 2, 0, 2, 3]);
    this.strokes = new THREE.Mesh(quad, new THREE.RawShaderMaterial({ name: 'overlay', ...params, vertexShader: glsl(VS), fragmentShader: glsl(FS) }));
    this.fills = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.RawShaderMaterial({ name: 'overlay-fill', ...params, vertexShader: glsl(FILL_VS), fragmentShader: glsl(FILL_FS) }));
    this.fills.renderOrder = -1;
    this.strokes.frustumCulled = this.fills.frustumCulled = false;
    this.scene.matrixWorldAutoUpdate = false;
    this.scene.add(this.fills, this.strokes);
  }

  draw(r: THREE.WebGLRenderer, items: OverlayItems): void {
    const A: number[] = [], B: number[] = [], S: number[] = [];
    const stroke = (a: ArrayLike<number>, ao: number, b: readonly number[], w: number, color: number, kind: number, alpha = 1) => { A.push(a[ao]!, a[ao + 1]!, a[ao + 2]!, w); B.push(b[0]!, b[1]!, b[2]!, color); S.push(kind, alpha); };
    const tri: number[] = [], triColor: number[] = [];
    for (const p of items.polygons ?? []) {
      const n = p.points.length / 3, v = (i: number) => [p.points[i * 3]!, p.points[i * 3 + 1]!, p.points[i * 3 + 2]!];
      for (let i = 1; i + 1 < n; i++) { tri.push(...v(0), ...v(i), ...v(i + 1)); triColor.push(p.color, p.color, p.color); }
      for (let i = 0; i < n; i++) stroke(p.points, i * 3, v((i + 1) % n), 1.1, p.color, 0);
    }
    const L = items.lines ?? [], R = items.arrows ?? [], C = items.arcs ?? [], P = items.points ?? [];
    for (let i = 0; i < L.length; i += 7) stroke(L, i, [L[i + 3]!, L[i + 4]!, L[i + 5]!], 0.9, L[i + 6]!, 0);
    for (let i = 0; i < C.length; i += 8) {
      const axis = new THREE.Vector3(C[i + 3], C[i + 4], C[i + 5]), sweep = Math.min(axis.length(), 5.9);
      if (sweep < 0.03) continue;
      axis.normalize();
      const x = new THREE.Vector3(Math.abs(axis.y) < 0.9 ? 0 : 1, Math.abs(axis.y) < 0.9 ? 1 : 0, 0).cross(axis).normalize(), y = axis.clone().cross(x), c = new THREE.Vector3(C[i], C[i + 1], C[i + 2]);
      const at = (t: number) => c.clone().addScaledVector(x, Math.cos(t) * C[i + 6]!).addScaledVector(y, Math.sin(t) * C[i + 6]!).toArray(), n = Math.max(3, Math.ceil(sweep * 7));
      for (let k = 0; k < n; k++) stroke(at((k / n) * sweep), 0, at(((k + 1) / n) * sweep), 1.2, C[i + 7]!, k === n - 1 ? 1 : 3);
    }
    for (let i = 0; i < R.length; i += 7) stroke(R, i, [R[i]! + R[i + 3]!, R[i + 1]! + R[i + 4]!, R[i + 2]! + R[i + 5]!], 1.3, R[i + 6]!, 1);
    for (let i = 0; i < P.length; i += 5) stroke(P, i, [P[i]!, P[i + 1]!, P[i + 2]!], P[i + 3]!, P[i + 4]!, 2);
    const g = new THREE.InstancedBufferGeometry(), q = this.strokes.geometry as THREE.InstancedBufferGeometry;
    g.index = q.index; g.setAttribute('position', q.getAttribute('position'));
    g.setAttribute('aA', new THREE.InstancedBufferAttribute(new Float32Array(A), 4));
    g.setAttribute('aB', new THREE.InstancedBufferAttribute(new Float32Array(B), 4));
    g.setAttribute('aStyle', new THREE.InstancedBufferAttribute(new Float32Array(S), 2));
    g.instanceCount = A.length / 4;
    this.strokes.geometry = g; q.dispose();
    const f = new THREE.BufferGeometry();
    f.setAttribute('position', new THREE.BufferAttribute(new Float32Array(tri), 3));
    f.setAttribute('aColor', new THREE.BufferAttribute(new Float32Array(triColor), 1));
    this.fills.geometry.dispose(); this.fills.geometry = f; this.fills.visible = tri.length > 0; this.strokes.visible = A.length > 0;
    r.setRenderTarget(null);
    r.render(this.scene, this.camera);
  }
}
