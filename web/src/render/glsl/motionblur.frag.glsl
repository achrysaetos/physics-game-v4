// Jimenez, "Next Generation Post Processing in Call of Duty: Advanced Warfare", 2014.
in vec2 vUv;
layout(location = 0) out vec4 o;
uniform sampler2D uSource, uTiles, gMotion, gDepth;
uniform float uShutter;
uniform vec2 uOutSize;
const int N = 8;
float zc, own, stride;
struct Tap { vec3 c; float z, reach, w; };
/** A sample `off` pixels away: something in front counts as far as its own streak reaches, something behind as far as the pixel's does. */
Tap tap(vec2 at, float off) {
  float z = linearDepth(textureLod(gDepth, at, 0.0).r), reach = 0.5 * length(textureLod(gMotion, at, 0.0).xy * uShutter * uOutSize);
  vec2 side = saturate(0.5 + vec2(40.0, -40.0) * (z - zc)), covers = saturate((vec2(own, reach) - off) / stride + 1.0);
  return Tap(textureLod(uSource, at, 0.0).rgb, z, reach, dot(side, covers));
}
void main() {
  vec4 c = textureLod(uSource, vUv, 0.0);
  o = c;
  vec2 vn = textureLod(uTiles, vUv, 0.0).xy;
  float len = length(vn * uOutSize);
  if (len < 0.6) return;
  vn *= min(1.0, 48.0 / len); len = min(len, 48.0);
  zc = linearDepth(textureLod(gDepth, vUv, 0.0).r); own = 0.5 * length(textureLod(gMotion, vUv, 0.0).xy * uShutter * uOutSize); stride = max(0.5 * len / float(N), 1.0);
  float jitter = ign(gl_FragCoord.xy, 0) - 0.5, w = 0.0; vec3 sum = vec3(0.0);
  for (int i = 0; i < N; i++) {
    float t = (float(i) + 0.5 + 0.8 * jitter) / float(N); vec2 step1 = 0.5 * vn * t;
    Tap a = tap(vUv + step1, 0.5 * len * t), b = tap(vUv - step1, 0.5 * len * t);
    // Behind a moving edge the far side stands in for what the near side hides.
    bvec2 mirror = bvec2(a.z > b.z, b.reach > a.reach);
    if (all(mirror)) a.w = b.w;
    if (!any(mirror)) b.w = a.w;
    sum += a.c * a.w + b.c * b.w; w += a.w + b.w;
  }
  w /= float(2 * N);
  o = vec4(sum / float(2 * N) + (1.0 - w) * c.rgb, c.a);
}
