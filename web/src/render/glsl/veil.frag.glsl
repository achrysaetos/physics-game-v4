in vec2 vUv;
layout(location = 0) out vec4 o;
uniform sampler2D uVeil, gDepth;
uniform vec2 uOutSize;
float depth(vec2 uv) { return linearDepth(textureLod(gDepth, uv, 0.0).r); }
/** Drawn at half size, so this takes those of the four neighbours that lie at this depth. */
vec4 laid(vec2 uv, float z) {
  vec2 size = vec2(textureSize(uVeil, 0)), at = uv * size - 0.5, f = fract(at);
  ivec2 b = ivec2(floor(at));
  vec4 sum = vec4(0.0); float w = 0.0;
  for (int k = 0; k < 4; k++) {
    ivec2 q = ivec2(k & 1, k >> 1), t = clamp(b + q, ivec2(0), ivec2(size) - 1);
    float e = abs(depth((vec2(t) + 0.5) / size) - z) / z;
    float g = (q.x == 0 ? 1.0 - f.x : f.x) * (q.y == 0 ? 1.0 - f.y : f.y) * exp(-min(e, 0.2) * 80.0) + 1e-8;
    sum += texelFetch(uVeil, t, 0) * g; w += g;
  }
  return sum / w;
}
/** Smoke is held back by what falls on it, and flame, which outshines smoke in the sun, by no more than that, so that it burns out a little. */
vec4 lying(vec4 v) { return vec4(eased(v.rgb, v.a, 2.5), v.a); }
void main() {
  if (dot(textureLod(uVeil, vUv, 0.0), vec4(1.0)) < 1e-4) discard;
  float z = depth(vUv);
  o = lying(laid(vUv, z));
  // The picture underneath has soft edges, but depth knows only one surface for each pixel: along an edge both sides count.
  vec2 at[4]; vec4 near;
  for (int k = 0; k < 4; k++) { at[k] = vUv + vec2(k < 2 ? k * 2 - 1 : 0, k < 2 ? 0 : k * 2 - 5) / uOutSize; near[k] = depth(at[k]); }
  vec4 apart = abs(near - z);
  if (max(max(apart.x, apart.y), max(apart.z, apart.w)) < 0.02 * z) return;
  o *= 0.4;
  for (int k = 0; k < 4; k++) o += 0.15 * lying(laid(at[k], near[k]));
}
