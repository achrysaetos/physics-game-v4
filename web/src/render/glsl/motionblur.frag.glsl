// McGuire et al. 2012, "A Reconstruction Filter for Plausible Motion Blur".
in vec2 vUv;
layout(location = 0) out vec4 o;
uniform sampler2D uSource, uTiles, gMotion, gDepth;
uniform float uShutter;
uniform vec2 uOutSize;
float soft(float a, float b) { return saturate(1.0 - (a - b) * 40.0); }
void main() {
  vec4 c = textureLod(uSource, vUv, 0.0);
  o = c;
  vec2 vn = textureLod(uTiles, vUv, 0.0).xy;
  float len = length(vn * uOutSize);
  if (len < 0.6) return;
  vn *= min(1.0, 48.0 / len);
  float zc = linearDepth(textureLod(gDepth, vUv, 0.0).r);
  vec2 vc = textureLod(gMotion, vUv, 0.0).xy * uShutter;
  float lc = max(length(vc * uOutSize), 0.5);
  float w = 1.0 / lc; vec3 sum = c.rgb * w;
  float jitter = ign(gl_FragCoord.xy, 0) - 0.5;
  const int N = 15;
  for (int i = 0; i < N; i++) {
    float t = mix(-0.5, 0.5, (float(i) + jitter + 0.5) / float(N));
    vec2 at = vUv + vn * t; float dist = length(vn * t * uOutSize);
    float zs = linearDepth(textureLod(gDepth, at, 0.0).r);
    float ls = max(length(textureLod(gMotion, at, 0.0).xy * uShutter * uOutSize), 0.5);
    float f = soft(zs, zc), b = soft(zc, zs);
    float a = f * saturate(1.0 - dist / ls) + b * saturate(1.0 - dist / lc)
      + (1.0 - smoothstep(0.95 * ls, 1.05 * ls, dist)) * (1.0 - smoothstep(0.95 * lc, 1.05 * lc, dist)) * 2.0;
    a /= ls;
    sum += textureLod(uSource, at, 0.0).rgb * a; w += a;
  }
  o = vec4(sum / w, c.a);
}
