in vec2 vUv;
layout(location = 0) out vec4 o;
uniform sampler2D uSource, uNear;
uniform vec2 uOutSize;
vec4 c; float r0;
vec3 sum = vec3(0.0), front = vec3(0.0); float w = 0.0, cover = 0.0;
/** Adds one tap that stands for `area` square pixels. Its light is spread evenly over its own circle. */
void tap(vec2 k, float area) {
  vec4 s = textureLod(uSource, vUv + k / uOutSize, 0.0);
  float rs = abs(s.a) * 0.5, d = length(k);
  bool ahead = s.a < min(c.a, 0.0) - 1.0;
  // Behind the pixel it can only spread as far as the pixel's own circle; behind a blurred rim it shows through all of it.
  if (s.a > c.a) rs = c.a < -1.0 ? r0 : min(rs, r0);
  float e = smoothstep(d - 0.75, d + 0.75, rs) * area / (PI * sq(max(rs, 0.56)));
  if (ahead) { front += s.rgb * e; cover += e; } else { sum += s.rgb * e; w += e; }
}
void main() {
  c = texelFetch(uSource, ivec2(gl_FragCoord.xy), 0); r0 = abs(c.a) * 0.5;
  float near = textureLod(uNear, vUv, 0.0).r * 0.5, own = r0 + 0.75;
  if (max(r0, near) < 0.5) { o = c; return; }
  float phi = ign(gl_FragCoord.xy, 0) * 6.2831853;
  w = 1.0 / (PI * sq(max(r0, 0.56))); sum = c.rgb * w;
  // Most taps fill the pixel's own circle; the rest look farther out for blurred things in front that reach over it.
  int N = uEffort.w, FAR = N;
  // Denser toward the middle, where things with a smaller circle than this pixel's still count.
  for (int i = 0; i < N; i++) {
    float t = (float(i) + 0.5) / float(N), a = float(i) * 2.3999632 + phi;
    tap(vec2(cos(a), sin(a)) * t * own, 2.0 * PI * own * own * t / float(N));
  }
  if (near > own) for (int i = 0; i < FAR; i++) {
    float t = (float(i) + 0.5) / float(FAR), a = float(i) * 2.3999632 + phi;
    tap(vec2(cos(a), sin(a)) * sqrt(mix(own * own, near * near, t)), PI * (near * near - own * own) / float(FAR));
  }
  // What lies in front is a veil over the rest, as thick as the share of the lens it covers.
  o = vec4(mix(sum / w, front / max(cover, 1e-5), saturate(cover)), c.a);
}
