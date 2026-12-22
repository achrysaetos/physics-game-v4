in vec2 vUv;
layout(location = 0) out vec4 oHit;   // reflected light, confidence
uniform sampler2D gDepth, gNormal, gParams, uLit;
vec3 ggxHalf(vec2 xi, float a, vec3 n) {
  float c = sqrt((1.0 - xi.x) / (1.0 + (a * a - 1.0) * xi.x)), s = sqrt(1.0 - c * c), f = 6.2831853 * xi.y;
  return basisFrom(n) * vec3(s * cos(f), s * sin(f), c);
}
void main() {
  vec2 uv = (floor(vUv * uRes.xy) + 0.5) * uRes.zw;
  float d = textureLod(gDepth, uv, 0.0).r;
  oHit = vec4(0.0);
  if (d >= 1.0) return;
  vec4 g = textureLod(gNormal, uv, 0.0);
  float coat = textureLod(gParams, uv, 0.0).x;
  float rough = coat > 0.3 ? min(g.z, 0.12) : g.z;
  if (rough > 0.62) return;
  vec3 p = worldAt(uv, d), n = octDecode(g.xy), v = normalize(p - uCam);
  vec2 xi = vec2(ign(gl_FragCoord.xy, uFrame), ign(gl_FragCoord.yx + 17.3, uFrame));
  xi.x *= 0.7;
  vec3 r = reflect(v, ggxHalf(xi, sq(rough), n));
  if (dot(r, n) < 0.02) r = reflect(v, n);
  float reach = 3.5;
  vec3 o = p + n * 0.004;
  vec4 a = uViewProj * vec4(o, 1.0), b = uViewProj * vec4(o + r * reach, 1.0);
  if (b.w < 0.05) return;
  vec3 A = a.xyz / a.w * 0.5 + 0.5, B = b.xyz / b.w * 0.5 + 0.5, D = B - A;
  // Clip the ray to the screen so that every step is spent on pixels.
  float t1 = 1.0;
  for (int k = 0; k < 2; k++) { float q = D[k] > 0.0 ? (1.0 - A[k]) / D[k] : D[k] < 0.0 ? -A[k] / D[k] : 1.0; t1 = min(t1, q); }
  D *= t1;
  float len = length(D.xy * uRes.xy);
  int steps = int(clamp(len / 6.0, 8.0, 36.0));
  float jitter = xi.y, prev = 0.0;
  for (int i = 0; i < steps; i++) {
    float t = (float(i) + jitter) / float(steps); t = mix(t * t, t, 0.35);
    vec3 c = A + D * t;
    float z = textureLod(gDepth, c.xy, 0.0).r;
    float gap = linearDepth(c.z) - linearDepth(z);
    if (gap > 0.0 && t * len > 1.5) {
      float lo = prev, hi = t;
      for (int k = 0; k < 5; k++) {
        float m = 0.5 * (lo + hi); vec3 q = A + D * m;
        if (linearDepth(q.z) > linearDepth(textureLod(gDepth, q.xy, 0.0).r)) hi = m; else lo = m;
      }
      vec3 q = A + D * hi;
      float zz = textureLod(gDepth, q.xy, 0.0).r;
      float g2 = linearDepth(q.z) - linearDepth(zz);
      if (zz < 1.0 && g2 < 0.06 + 0.02 * gap) {
        vec3 hn = octDecode(textureLod(gNormal, q.xy, 0.0).xy);
        if (dot(hn, r) < 0.15) {
          vec2 e = min(q.xy, 1.0 - q.xy);
          float conf = smoothstep(0.0, 0.05, min(e.x, e.y)) * smoothstep(0.62, 0.45, rough);
          vec3 c = textureLod(uLit, q.xy, 0.0).rgb;
          oHit = vec4(min(c, vec3(12.0)) * conf, conf);
          return;
        }
      }
    }
    prev = t;
  }
}
