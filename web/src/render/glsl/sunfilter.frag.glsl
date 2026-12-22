// Averages the shadow mask along each surface, never wider than the soft edge itself, so contact edges stay sharp.
in vec2 vUv;
layout(location = 0) out vec4 oSun;
uniform sampler2D uRaw2, gDepth, gNormal;
uniform vec2 uStride;
void main() {
  ivec2 px = ivec2(gl_FragCoord.xy), hi = ivec2(uRes.xy) - 1;
  vec4 c = texelFetch(uRaw2, px, 0);
  oSun = c;
  float lo = c.r, top = c.r;
  for (int k = 0; k < 4; k++) { float v = texelFetch(uRaw2, clamp(px + ivec2[4](ivec2(2, 1), ivec2(-1, 2), ivec2(-2, -1), ivec2(1, -2))[k], ivec2(0), hi), 0).r; lo = min(lo, v); top = max(top, v); }
  if (top - lo < 0.004) return;
  float z = linearDepth(texelFetch(gDepth, px, 0).r), px2m = 2.0 * z * uProjInfo.y * uRes.w;
  vec3 n = octDecode(texelFetch(gNormal, px, 0).xy), p = worldAt(vUv, texelFetch(gDepth, px, 0).r);
  float sum = 0.0, w = 0.0, wide = 0.0;
  for (int i = -3; i <= 3; i++) {
    ivec2 q = clamp(px + ivec2(uStride * float(i)), ivec2(0), hi);
    vec4 s = texelFetch(uRaw2, q, 0);
    float d = texelFetch(gDepth, q, 0).r;
    vec3 at = worldAt((vec2(q) + 0.5) * uRes.zw, d);
    float r = max(max(c.g, s.g) * 16.0 * 0.45, 0.35), k = float(i) * length(uStride);
    float g = exp(-0.5 * sq(k / r)) * exp(-abs(dot(at - p, n)) / (px2m * (0.75 + 0.5 * abs(k)))) * step(0.5, s.a);
    sum += s.r * g; wide += s.g * g; w += g;
  }
  if (w > 1e-3) oSun = vec4(sum / w, wide / w, 0.0, 1.0);
}
