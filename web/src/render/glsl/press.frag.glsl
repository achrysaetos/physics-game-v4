// Packs a 4x4 block into BC7 mode 6: one line through RGBA space, 16 steps along it.
in vec2 vUv;
layout(location = 0) out uvec4 oBlock;
uniform sampler2D uImage;
uniform vec2 uSize;        // texels of this level
uniform float uLevel;
uniform float uSrgb;
vec4 texels[16];
vec4 encode(vec4 c) { return vec4(mix(c.rgb, mix(12.92 * c.rgb, 1.055 * pow(max(c.rgb, vec3(1e-6)), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c.rgb)), uSrgb), c.a) * 255.0; }
uvec4 snap(vec4 e, out uint p) {
  vec4 a = clamp(floor(e * 0.5 + 0.5), 0.0, 127.0), b = clamp(floor((e - 1.0) * 0.5 + 0.5), 0.0, 127.0);
  vec4 da = e - a * 2.0, db = e - b * 2.0 - 1.0;
  p = dot(da, da) <= dot(db, db) ? 0u : 1u;
  return uvec4(p == 0u ? a : b);
}
void put(inout uvec4 o, inout int at, uint v, int n) {
  int w = at >> 5, s = at & 31;
  o[w] |= v << s;
  if (s + n > 32) o[w + 1] |= v >> (32 - s);
  at += n;
}
void main() {
  vec2 corner = floor(gl_FragCoord.xy) * 4.0;
  vec4 mean = vec4(0.0);
  for (int i = 0; i < 16; i++) {
    vec2 q = min(corner + vec2(i & 3, i >> 2), uSize - 1.0) + 0.5;
    texels[i] = encode(textureLod(uImage, q / uSize, uLevel)); mean += texels[i];
  }
  mean /= 16.0;
  mat4 cov = mat4(0.0);
  for (int i = 0; i < 16; i++) { vec4 d = texels[i] - mean; cov += outerProduct(d, d); }
  vec4 axis = vec4(1.0, 1.1, 0.9, 0.3);
  for (int i = 0; i < 5; i++) { axis = cov * axis; axis /= max(max(abs(axis.x), abs(axis.y)), max(max(abs(axis.z), abs(axis.w)), 1e-6)); }
  axis = dot(axis, axis) > 1e-6 ? normalize(axis) : vec4(0.5);
  float lo = 1e9, hi = -1e9;
  for (int i = 0; i < 16; i++) { float t = dot(texels[i] - mean, axis); lo = min(lo, t); hi = max(hi, t); }
  vec4 a = mean + axis * lo, b = mean + axis * hi;
  // One least-squares pass: the best line for the steps the first guess picks.
  vec4 span = b - a; float len = max(dot(span, span), 1e-6);
  float aa = 0.0, ab = 0.0, bb = 0.0; vec4 ax = vec4(0.0), bx = vec4(0.0);
  for (int i = 0; i < 16; i++) { float t = floor(saturate(dot(texels[i] - a, span) / len) * 15.0 + 0.5) / 15.0, s = 1.0 - t; aa += s * s; ab += s * t; bb += t * t; ax += texels[i] * s; bx += texels[i] * t; }
  float det = aa * bb - ab * ab;
  if (det > 1e-3) { a = clamp((ax * bb - bx * ab) / det, 0.0, 255.0); b = clamp((bx * aa - ax * ab) / det, 0.0, 255.0); }
  uint pa, pb; uvec4 qa = snap(a, pa), qb = snap(b, pb);
  a = vec4(qa * 2u + pa); b = vec4(qb * 2u + pb); span = b - a; len = max(dot(span, span), 1e-6);
  uint step4[16];
  for (int i = 0; i < 16; i++) step4[i] = uint(saturate(dot(texels[i] - a, span) / len) * 15.0 + 0.5);
  if (step4[0] > 7u) {
    uvec4 q = qa; qa = qb; qb = q; uint p = pa; pa = pb; pb = p;
    for (int i = 0; i < 16; i++) step4[i] = 15u - step4[i];
  }
  uvec4 o = uvec4(0u); int at = 0;
  put(o, at, 64u, 7);
  for (int c = 0; c < 4; c++) { put(o, at, qa[c], 7); put(o, at, qb[c], 7); }
  put(o, at, pa, 1); put(o, at, pb, 1);
  put(o, at, step4[0], 3);
  for (int i = 1; i < 16; i++) put(o, at, step4[i], 4);
  oBlock = o;
}
