in vec2 vUv;
layout(location = 0) out vec4 o;
uniform sampler2D uSource;
uniform vec2 uOutSize;
uniform float uMaxCoc;
vec4 c; float r0;
vec3 sum; float w;
/** Adds one tap that stands for `area` square pixels. Its light is spread evenly over its own circle. */
void tap(vec2 k, float area) {
  vec4 s = textureLod(uSource, vUv + k / uOutSize, 0.0);
  float rs = abs(s.a) * 0.5, d = length(k);
  // Behind the pixel: it can only spread as far as the pixel's own circle.
  if (s.a > c.a) rs = min(rs, r0);
  float e = smoothstep(d - 0.75, d + 0.75, rs) * area / (PI * sq(max(rs, 0.56)));
  sum += s.rgb * e; w += e;
}
void main() {
  c = texelFetch(uSource, ivec2(gl_FragCoord.xy), 0); r0 = abs(c.a) * 0.5;
  float R = uMaxCoc * 0.5, own = min(r0 + 0.75, R), phi = ign(gl_FragCoord.xy, 0) * 6.2831853;
  w = 1.0 / (PI * sq(max(r0, 0.56))); sum = c.rgb * w;
  // Most taps fill the pixel's own circle; the rest look farther out for blurred things in front that reach over it.
  const int N = 36, FAR = 20;
  for (int i = 0; i < N; i++) tap(vogel(i, N, phi) * own, PI * own * own / float(N));
  if (R > own + 1.0) for (int i = 0; i < FAR; i++) {
    float t = (float(i) + 0.5) / float(FAR), a = float(i) * 2.3999632 + phi;
    tap(vec2(cos(a), sin(a)) * sqrt(mix(own * own, R * R, t)), PI * (R * R - own * own) / float(FAR));
  }
  o = vec4(sum / w, c.a);
}
