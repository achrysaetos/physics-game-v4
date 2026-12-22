in vec2 vUv;
layout(location = 0) out vec4 oAir;   // light scattered in, share of the background that gets through
uniform sampler2D gDepth;
void main() {
  vec2 uv = (floor(vUv * uRes.xy) + 0.5) * uRes.zw;
  float d = textureLod(gDepth, uv, 0.0).r;
  vec3 end = worldAt(uv, min(d, 0.9999)), ray = end - uCam;
  float len = length(ray); vec3 v = ray / len;
  vec3 inv = 1.0 / (v + vec3(equal(v, vec3(0.0))) * 1e-6);
  vec3 a = (uAirMin - uCam) * inv, b = (uAirMin + uAirSize - uCam) * inv, lo = min(a, b), hi = max(a, b);
  float t0 = max(max(lo.x, max(lo.y, lo.z)), 0.0), t1 = min(min(hi.x, min(hi.y, hi.z)), len);
  oAir = vec4(0.0, 0.0, 0.0, 1.0);
  if (t1 <= t0) return;
  const int N = 28;
  float dt = (t1 - t0) / float(N), jitter = ign(gl_FragCoord.xy, uFrame), T = 1.0;
  vec3 L = vec3(0.0);
  for (int i = 0; i < N; i++) {
    vec3 p = uCam + v * (t0 + (float(i) + jitter) * dt);
    float s = airDensity(p), k = exp(-s * dt);
    L += T * (1.0 - k) * 0.92 * airLight(p, v);
    T *= k;
  }
  oAir = vec4(L, T);
}
