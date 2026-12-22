// Reflection probes: a row a probe, a column a roughness step, each tile an octahedral map.
uniform sampler2D uProbes;
#ifdef OUTSIDE
#define PROBE_ROWS 14.0
uniform vec4 uProbePos[14];    // the room's six, then the street's
uniform vec4 uProbeClear[8];   // how far the street is clear round each of those: x and z from, x and z to
#else
#define PROBE_ROWS 6.0
uniform vec4 uProbePos[6];
#endif
uniform int uProbeCount;
uniform float uProbeScale;
uniform vec3 uRoomMin, uRoomMax;
#define PROBE_STEPS 6.0
#define PROBE_TILE 128.0
vec3 probeTile(int row, float col, vec3 d) {
  vec2 e = octEncode(d) * 0.5 + 0.5;
  vec2 px = vec2(col, float(row)) * PROBE_TILE + 1.0 + e * (PROBE_TILE - 2.0);
  return textureLod(uProbes, px / vec2(PROBE_TILE * PROBE_STEPS, PROBE_TILE * PROBE_ROWS), 0.0).rgb;
}
#ifdef OUTSIDE
/** Out in the street, where a ray either meets the houses beside the probe or leaves by the top. */
vec3 streetRadiance(vec3 p, vec3 r, float rough) {
  vec3 inv = 1.0 / (r + vec3(equal(r, vec3(0.0))) * 1e-5);
  float col = saturate(rough) * (PROBE_STEPS - 1.0), c0 = floor(col), f = col - c0, c1 = min(c0 + 1.0, PROBE_STEPS - 1.0);
  float w[8]; float best = 0.0; int n = uProbeCount - 6;
  for (int i = 0; i < n; i++) { vec3 e = p - uProbePos[6 + i].xyz; w[i] = 1.0 / sq(dot(e, e) + 2.0); best = max(best, w[i]); }
  vec3 sum = vec3(0.0); float total = 1e-9;
  for (int i = 0; i < n; i++) {
    float k = w[i] - best * 0.06; if (k <= 0.0) continue;
    vec3 lo = vec3(uProbeClear[i].x, 0.0, uProbeClear[i].y), hi = vec3(uProbeClear[i].z, 90.0, uProbeClear[i].w), q = clamp(p, lo + 0.01, hi - 0.01), far3 = max((lo - q) * inv, (hi - q) * inv);
    vec3 d = normalize(mix(q + r * min(far3.x, min(far3.y, far3.z)) - uProbePos[6 + i].xyz, r * 12.0, sq(rough)));
    vec3 c = probeTile(6 + i, c0, d);
    if (f > 0.01) c = mix(c, probeTile(6 + i, c1, d), f);
    sum += c * k; total += k;
  }
  return sum / total * uProbeScale;
}
#endif
vec3 probeRadiance(vec3 p, vec3 r, float rough) {
  if (uProbeCount == 0) return giRadiance(uGi, p, r);
#ifdef OUTSIDE
  if (outdoors(p)) return streetRadiance(p, r, rough);
  const int uRoomProbes = 6;
#else
#define uRoomProbes uProbeCount
#endif
  vec3 inv = 1.0 / (r + vec3(equal(r, vec3(0.0))) * 1e-5);
  vec3 q = clamp(p, uRoomMin + 0.01, uRoomMax - 0.01);
  vec3 far3 = max((uRoomMin - q) * inv, (uRoomMax - q) * inv);
  vec3 hit = q + r * min(far3.x, min(far3.y, far3.z));
  float col = saturate(rough) * (PROBE_STEPS - 1.0), c0 = floor(col), f = col - c0, c1 = min(c0 + 1.0, PROBE_STEPS - 1.0);
  float w[6]; float best = 0.0;
  for (int i = 0; i < uRoomProbes; i++) { vec3 e = (p - uProbePos[i].xyz) * vec3(1.0, 0.6, 1.0); w[i] = 1.0 / sq(dot(e, e) + 0.15); best = max(best, w[i]); }
  vec3 sum = vec3(0.0); float total = 0.0;
  for (int i = 0; i < uRoomProbes; i++) {
    float k = w[i] - best * 0.06; if (k <= 0.0) continue;
    vec3 d = normalize(mix(hit - uProbePos[i].xyz, r * 4.0, sq(rough)));
    vec3 c = probeTile(i, c0, d);
    if (f > 0.01) c = mix(c, probeTile(i, c1, d), f);
    sum += c * k; total += k;
  }
  return sum / total * uProbeScale;
}
