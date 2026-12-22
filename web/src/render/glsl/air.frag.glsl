in vec2 vUv;
layout(location = 0) out vec4 oAir;   // light scattered in, share of the background that gets through
uniform sampler2D gDepth;
#define STOPS 4   // the room's own light changes slowly along a ray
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
  float dt = (t1 - t0) / float(uEffort.x), jitter = ign(gl_FragCoord.xy, uFrame), T = 1.0;
  vec3 L = vec3(0.0), room[STOPS + 1];
  for (int i = 0; i <= STOPS; i++) room[i] = airGlow(uCam + v * mix(t0, t1, float(i) / float(STOPS)));
  for (int i = 0; i < uEffort.x; i++) {
    vec3 p = uCam + v * (t0 + (float(i) + jitter) * dt);
    float s = airDensity(p), k = exp(-s * dt), at = (float(i) + jitter) / float(uEffort.x) * float(STOPS); int a = min(int(at), STOPS - 1);
    L += T * (1.0 - k) * 0.92 * (mix(room[a], room[a + 1], at - float(a)) + airBeam(p, v));
    T *= k;
  }
  oAir = vec4(L, T);
}
