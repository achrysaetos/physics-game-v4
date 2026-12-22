in vec2 vUv; layout(location = 0) out vec4 o;
uniform sampler2D uSource, uBloom;
uniform vec2 uOutSize;
uniform float uGrain;
uniform int uDebug;
uniform float uSquashed;
// AgX (Troy Sobotka), after Benjamin Wrensch's polynomial fit.
vec3 agx(vec3 v) {
  v = mat3(0.842479062253094, 0.0423282422610123, 0.0423756549057051,
           0.0784335999999992, 0.878468636469772, 0.0784336,
           0.0792237451477643, 0.0791661274605434, 0.879142973793104) * v;
  v = clamp(log2(max(v, 1e-10)), -12.47393, 4.026069);
  v = (v + 12.47393) / 16.5;
  vec3 a = v * v, b = a * a;
  v = 15.5 * b * a - 40.14 * b * v + 31.96 * b - 6.868 * a * v + 0.4298 * a + 0.1191 * v - 0.00232;
  // A little contrast and colour back, as a camera's standard picture profile has.
  float y = luma(v); v = pow(max(v, vec3(0.0)), vec3(1.16)); y = luma(v); v = y + 1.18 * (v - y);
  v = mat3(1.19687900512017, -0.0528968517574562, -0.0529716355144438,
           -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
           -0.0990297440797205, -0.0989611768448433, 1.15107367264116) * v;
  return pow(max(v, vec3(0.0)), vec3(2.2));
}
vec3 srgb(vec3 c) { return mix(12.92 * c, 1.055 * pow(max(c, vec3(1e-6)), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c)); }
void main() {
  vec3 c = textureLod(uSource, vUv, 0.0).rgb;
  if (uSquashed > 0.5) c = unsquash(c);
  if (uDebug == 0) {
    c = mix(c, textureLod(uBloom, vUv, 0.0).rgb * 0.5, 0.05);
    vec2 q = (vUv - 0.5) * vec2(uOutSize.x / uOutSize.y, 1.0);
    c *= 1.0 / sq(1.0 + 0.10 * dot(q, q));
    c = srgb(agx(c));
    // Sensor grain: strongest in the lower mid-tones, soft over about a pixel.
    ivec2 px = ivec2(gl_FragCoord.xy);
    float g = 0.0;
    g += hashi(ivec3(px, uFrame & 1023)).x + hashi(ivec3(px, uFrame & 1023)).y - 1.0;
    g += 0.5 * (hashi(ivec3(px + ivec2(1, 0), uFrame & 1023)).x + hashi(ivec3(px + ivec2(0, 1), uFrame & 1023)).x - 1.0);
    float y = luma(c);
    c += g * uGrain * (0.35 + 1.3 * sqrt(saturate(y)) * (1.0 - y));
  } else c = srgb(saturate(c * 2.0));
  o = vec4(c, 1.0);
}
