in vec2 vUv;
uniform sampler2D gDepth;
// The face's own normal, from whichever neighbours lie on the same surface.
vec3 faceNormal(vec3 p, float d, vec3 fallback) {
  vec2 t = uRes.zw;
  float l = textureLod(gDepth, vUv - vec2(t.x, 0), 0.0).r, r = textureLod(gDepth, vUv + vec2(t.x, 0), 0.0).r;
  float b = textureLod(gDepth, vUv - vec2(0, t.y), 0.0).r, a = textureLod(gDepth, vUv + vec2(0, t.y), 0.0).r;
  vec3 dx = abs(l - d) < abs(r - d) ? p - worldAt(vUv - vec2(t.x, 0), l) : worldAt(vUv + vec2(t.x, 0), r) - p;
  vec3 dy = abs(b - d) < abs(a - d) ? p - worldAt(vUv - vec2(0, t.y), b) : worldAt(vUv + vec2(0, t.y), a) - p;
  vec3 n = normalize(cross(dx, dy));
  return dot(n, fallback) > 0.5 ? n : fallback;
}
