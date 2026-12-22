in vec2 vUv;
layout(location = 0) out vec4 o;
uniform sampler2D uVeil, gDepth;
void main() {
  if (dot(textureLod(uVeil, vUv, 0.0), vec4(1.0)) < 1e-4) discard;
  // Drawn at half size; pick the neighbours at this depth.
  float d = textureLod(gDepth, vUv, 0.0).r, z = linearDepth(d);
  vec2 size = vec2(textureSize(uVeil, 0)), at = vUv * size - 0.5, f = fract(at);
  ivec2 b = ivec2(floor(at));
  vec4 sum = vec4(0.0); float w = 0.0;
  for (int k = 0; k < 4; k++) {
    ivec2 q = ivec2(k & 1, k >> 1), t = clamp(b + q, ivec2(0), ivec2(size) - 1);
    float e = abs(linearDepth(textureLod(gDepth, (vec2(t) + 0.5) / size, 0.0).r) - z);
    float g = (q.x == 0 ? 1.0 - f.x : f.x) * (q.y == 0 ? 1.0 - f.y : f.y) * exp(-min(e, 5.0) * 12.0) + 1e-5;
    sum += texelFetch(uVeil, t, 0) * g; w += g;
  }
  o = sum / w;
}
