// GGX-weighted copies of the captured cube, one octahedral tile a roughness step.
in vec2 vUv;
layout(location = 0) out vec4 o;
uniform samplerCube uCube;
uniform float uRoughStep;
uniform float uCubeSize;
void main() {
  vec2 e = ((vUv * 128.0) - 1.0) / 126.0;
  // Past the border the map folds over itself.
  vec2 s = e * 2.0 - 1.0;
  if (abs(s.x) > 1.0) s = vec2(sign(s.x) * (2.0 - abs(s.x)), -s.y);
  if (abs(s.y) > 1.0) s = vec2(-s.x, sign(s.y) * (2.0 - abs(s.y)));
  vec3 n = octDecode(s);
  if (uRoughStep < 0.01) { o = vec4(min(textureLod(uCube, n, 0.0).rgb, vec3(60.0)), 1.0); return; }
  float a = uRoughStep * uRoughStep; mat3 b = basisFrom(n);
  vec3 sum = vec3(0.0); float w = 0.0; const int N = 96;
  float sa = 4.0 * PI / (6.0 * uCubeSize * uCubeSize);
  for (int i = 0; i < N; i++) {
    float u = (float(i) + 0.5) / float(N), f = float(i) * 2.39996323;
    float c = sqrt((1.0 - u) / (1.0 + (a * a - 1.0) * u)), si = sqrt(1.0 - c * c);
    vec3 h = vec3(si * cos(f), si * sin(f), c), l = vec3(2.0 * h.z * h.x, 2.0 * h.z * h.y, 2.0 * h.z * h.z - 1.0);
    if (l.z <= 0.0) continue;
    float pdf = D_GGX(a * a, h.z) * 0.25, lod = 0.5 * log2(1.0 / (float(N) * pdf + 1e-4) / sa) + 1.0;
    sum += min(textureLod(uCube, b * l, clamp(lod, 0.0, 6.0)).rgb, vec3(60.0)) * l.z; w += l.z;
  }
  o = vec4(sum / max(w, 1e-4), 1.0);
}
