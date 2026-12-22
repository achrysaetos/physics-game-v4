in vec2 vUv; layout(location = 0) out vec4 o;
uniform sampler2D uSource, uBloom;
uniform sampler2D uAround;   // log2 of the light and of the things' own lightness around each point, at a sixteenth of the size
uniform sampler2D gAlbedo;
uniform sampler2D uSeen, uNear, uTiles;   // blur circles: this pixel's in alpha, the widest in front of it, the farthest anything here moves
uniform vec2 uBlurs;                      // whether the last two were made for this picture
uniform vec2 uOutSize;
uniform float uGrain;
uniform mat3 uWhite;       // white balance
uniform int uDebug;
uniform float uLinear;
uniform sampler2D uFilmGrain;
uniform sampler2D uMeter;     // stops the lens is opened by
// AgX (Troy Sobotka) worked in Rec. 2020 as Blender does, after Benjamin Wrensch's polynomial fit.
vec3 agx(vec3 v) {
  v = mat3(0.6274, 0.0691, 0.0164, 0.3293, 0.9195, 0.0880, 0.0433, 0.0113, 0.8956) * v;
  v = mat3(0.856627153315983, 0.137318972929847, 0.11189821299995,
           0.0951212405381588, 0.761241990602591, 0.0767994186031903,
           0.0482516061458583, 0.101439036467562, 0.811302368396859) * v;
  v = clamp(log2(max(v, 1e-10)), -12.47393, 4.026069);
  v = (v + 12.47393) / 16.5;
  // The "medium high contrast" look, but its shoulder still reaches white only at the end of the range, so that
  // plaster in full sun keeps its texture.
  vec3 c = (v - 0.4) * 1.2 + 0.4;
  v = clamp(mix(c, 0.76 + (v - 0.7) * 0.8, step(0.7, v)), 0.0, 1.0);
  vec3 a = v * v, b = a * a;
  v = 15.5 * b * a - 40.14 * b * v + 31.96 * b - 6.868 * a * v + 0.4298 * a + 0.1191 * v - 0.00232;
  // The curve bleaches what it brightens; sunlit skin keeps some of its colour.
  v = max(mix(vec3(dot(v, vec3(0.2627, 0.678, 0.0593))), v, 1.25), vec3(0.0));
  v = mat3(1.1271005818144368, -0.1413297634984383, -0.14132976349843826,
           -0.11060664309660323, 1.157823702216272, -0.11060664309660294,
           -0.016493938717834573, -0.016493938717834257, 1.2519364065950405) * v;
  v = pow(max(v, vec3(0.0)), vec3(2.2));
  return max(mat3(1.6605, -0.1246, -0.0182, -0.5876, 1.1329, -0.1006, -0.0728, -0.0083, 1.1187) * v, vec3(0.0));
}
float held(float c) {
  float y = log2(max(c, 1e-4)), own = 0.0, lo = 1e3, hi = -1e3, soft = 0.0;
  for (int i = 0; i < 5; i++) {
    vec2 d = i == 0 ? vec2(0.0) : i < 3 ? vec2(float(i * 2 - 3), 0.0) : vec2(0.0, float(i * 2 - 7));
    float a = log2(paper(textureLod(gAlbedo, vUv + d * uRes.zw, 0.0).rgb));
    if (i == 0) own = a;
    lo = min(lo, y - a); hi = max(hi, y - a);
  }
  // Where the lens or a movement blurs the picture, the things' own lightness is blurred with it.
  float wide = 0.5 * max(abs(texelFetch(uSeen, ivec2(gl_FragCoord.xy), 0).a), max(uBlurs.x * textureLod(uNear, vUv, 0.0).r, uBlurs.y * length(textureLod(uTiles, vUv, 0.0).xy * uOutSize)));
  if (wide > 0.75) {
    float mean = 0.0, all = 0.0;
    for (int i = 0; i < 16; i++) {
      // Hardly any weight at the rim, or each tap that crosses an edge would draw a line.
      vec2 d = vogel(i, 16, 0.0); float g = sq(1.0 - 0.95 * dot(d, d));
      mean += paper(textureLod(gAlbedo, vUv + d * 1.4 * wide / uOutSize, 0.0).rgb) * g; all += g;
    }
    float a = log2(mean / all); soft = smoothstep(0.75, 2.5, wide);
    own = mix(own, a, soft); lo = mix(lo, y - a - 0.5, soft); hi = mix(hi, y - a + 0.5, soft);
  }
  // Nine cells in a smooth window: with fewer, a cell beside a dark thing that holds only the bright floor behind it shows as a block.
  vec2 size = vec2(textureSize(uAround, 0)), at = vUv * size, f = fract(at) - 0.5; ivec2 b = ivec2(floor(at)), last = ivec2(size) - 1;
  vec2 sum = vec2(y - own, own) * 0.02; float w = 0.02;
  for (int i = 0; i < 9; i++) {
    ivec2 o = ivec2(i % 3, i / 3) - 1; vec2 a = texelFetch(uAround, clamp(b + o, ivec2(0), last), 0).rg, g = mix(0.75 - f * f, 0.5 * (0.5 + vec2(o) * f) * (0.5 + vec2(o) * f), abs(vec2(o)));
    float k = g.x * g.y * exp(-sq((a.x - clamp(a.x, lo, hi)) / mix(1.1, 2.0, soft))); sum += a * k; w += k;
  }
  sum /= w;
  float much = over(sum.x);
  // The film's own shoulder flattens what is left of the detail up there, so it is given a little more.
  return exp2(-(1.0 - SLOPE) * much + 0.6 * clamp(y - sum.x - sum.y, -1.0, 1.0) * min(much / 3.0, 1.0));
}
vec3 srgb(vec3 c) { return mix(12.92 * c, 1.055 * pow(max(c, vec3(1e-6)), vec3(1.0 / 2.4)) - 0.055, step(0.0031308, c)); }
void main() {
  vec3 c = textureLod(uSource, vUv, 0.0).rgb;
  if (uLinear > 0.5) { o = vec4((log2(max(c, 1e-6)) + 10.0) / 16.0, 1.0); return; }
  if (uDebug == 0) {
    vec3 seen = c; c = mix(c, textureLod(uBloom, vUv, 0.0).rgb * 0.5, 0.05);
    // What lies behind and what hangs in the air are held back each by its own light: smoke by what falls on it, and flame, which
    // outshines smoke in the sun, by no more than that, so that it burns out a little. More light must never be held back less, or a
    // line shows where flame thins into smoke.
    vec4 air = airborne(vUv);
    float lit = log2(max(luma(air.rgb), 1e-6) / max(air.a, 1e-4));
    float hold = held(behind(max(luma(seen), 1e-4), air)), dim = exp2(-(1.0 - SLOPE) * min(over(lit), 2.5));
    // By shares and not by taking the one from the other: the lens has moved the picture a little since the air was drawn into it.
    c *= mix(vec3(hold), vec3(dim), clamp(air.rgb / max(c, vec3(1e-4)), 0.0, 1.0));
    c *= exp2(texelFetch(uMeter, ivec2(0), 0).r);
    vec2 q = (vUv - 0.5) * vec2(uOutSize.x / uOutSize.y, 1.0);
    c *= 1.0 / sq(1.0 + 0.10 * dot(q, q));
    c = srgb(agx(max(uWhite * c, vec3(0.0))));
    // Sensor grain: strongest in the lower mid-tones, soft over about a pixel.
    float g = texelFetch(uFilmGrain, (ivec2(gl_FragCoord.xy) + ivec2(hashi(ivec3(uFrame, 3, 5)).xy * 256.0)) & 255, 0).r * 3.0 - 1.5;
    float y = luma(c);
    c += g * uGrain * (0.35 + 1.3 * sqrt(saturate(y)) * (1.0 - y));
  } else c = srgb(saturate(c * 2.0));
  o = vec4(c, 1.0);
}
