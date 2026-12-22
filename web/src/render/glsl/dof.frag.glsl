in vec2 vUv;
layout(location = 0) out vec4 o;
uniform sampler2D uSource;
uniform vec2 uOutSize;
uniform float uMaxCoc;
void main() {
  vec4 c = texelFetch(uSource, ivec2(gl_FragCoord.xy), 0);
  float r0 = abs(c.a) * 0.5, R = uMaxCoc * 0.5;
  vec3 sum = c.rgb; float w = 1.0;
  const int N = 44;
  float phi = ign(gl_FragCoord.xy, 0) * 6.2831853;
  for (int i = 0; i < N; i++) {
    vec2 k = vogel(i, N, phi) * R; float d = length(k);
    vec4 s = textureLod(uSource, vUv + k / uOutSize, 0.0);
    float rs = abs(s.a) * 0.5;
    // Behind the pixel: it can only spread as far as the pixel's own circle.
    if (s.a > c.a) rs = min(rs, max(r0, 0.0));
    float m = smoothstep(d - 0.75, d + 0.75, rs);
    // A sample's light is spread over its circle.
    float e = m * min(1.0, sq(R) / max(rs * rs, 1.0) * 0.15 + 0.4);
    sum += s.rgb * e; w += e;
  }
  o = vec4(sum / w, c.a);
}
