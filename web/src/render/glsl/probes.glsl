// Reflection probes: octahedral maps in a 2D array, one mip per roughness step.
uniform sampler2DArray uProbes;
uniform vec4 uProbePos[6];       // xyz, 1 when used
uniform int uProbeCount;
uniform float uProbeMips;
uniform float uProbeScale;
uniform vec3 uRoomMin, uRoomMax;
vec3 probeRadiance(vec3 p, vec3 r, float rough) {
  if (uProbeCount == 0) return giRadiance(uGi, p, r);
  vec3 inv = 1.0 / (r + vec3(equal(r, vec3(0.0))) * 1e-5);
  vec3 q = clamp(p, uRoomMin + 0.01, uRoomMax - 0.01);
  vec3 far3 = max((uRoomMin - q) * inv, (uRoomMax - q) * inv);
  vec3 hit = q + r * min(far3.x, min(far3.y, far3.z));
  float lod = sqrt(rough) * 1.0 * (uProbeMips - 1.0);
  int i0 = 0, i1 = 0; float d0 = 1e9, d1 = 1e9;
  for (int i = 0; i < uProbeCount; i++) {
    vec3 e = p - uProbePos[i].xyz; float d = dot(e, e);
    if (d < d0) { d1 = d0; i1 = i0; d0 = d; i0 = i; } else if (d < d1) { d1 = d; i1 = i; }
  }
  vec3 a = textureLod(uProbes, vec3(octEncode(normalize(hit - uProbePos[i0].xyz)) * 0.5 + 0.5, float(i0)), lod).rgb;
  if (uProbeCount == 1) return a * uProbeScale;
  vec3 b = textureLod(uProbes, vec3(octEncode(normalize(hit - uProbePos[i1].xyz)) * 0.5 + 0.5, float(i1)), lod).rgb;
  float w0 = 1.0 / (d0 + 0.05), w1 = 1.0 / (d1 + 0.05);
  w1 *= smoothstep(1.0, 0.6, d0 / max(d1, 1e-4)) > 0.0 ? 1.0 : 1.0;
  return (a * w0 + b * w1) / (w0 + w1) * uProbeScale;
}
