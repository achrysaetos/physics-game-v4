in vec2 vUv;
layout(location = 0) out vec4 oColor;
uniform sampler2D gAlbedo, gNormal, gIndirect, gParams, gDepth, gMotion;
uniform sampler2D uLit, uSsr, uAir, uLight, uAround;
uniform int uDebug;
vec4 reflection(vec2 uv, float z, float rough) {
  vec2 size = vec2(textureSize(uSsr, 0));
  vec4 sum = vec4(0.0); float w = 1e-4;
  float spread = mix(0.7, 2.0, saturate(rough * 2.5));
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec2 at = uv + vec2(x, y) * spread / size;
    float e = abs(linearDepth(textureLod(gDepth, at, 0.0).r) - z);
    float k = exp(-e * 12.0) * exp(-0.5 * float(x * x + y * y));
    sum += textureLod(uSsr, at, 0.0) * k; w += k;
  }
  return sum / w;
}
void main() {
  ivec2 px = ivec2(gl_FragCoord.xy);
  float depth = texelFetch(gDepth, px, 0).r;
  vec4 lit = texelFetch(uLit, px, 0); vec3 c = lit.rgb;
  if (depth < 1.0) {
    vec4 g0 = texelFetch(gAlbedo, px, 0), g1 = texelFetch(gNormal, px, 0), g4 = texelFetch(gParams, px, 0);
    vec3 baked = texelFetch(gIndirect, px, 0).rgb;
    int cls = int(g0.a * 255.0 + 0.5);
    vec3 albedo = g0.rgb * g0.rgb, p = worldAt(vUv, depth), n = octDecode(g1.xy), v = normalize(uCam - p);
    float nv = clamp(dot(n, v), 1e-3, 1.0), rough = g1.z;
    vec3 f0 = mix(vec3(cls == CLASS_SKIN ? 0.028 : 0.04), albedo, g1.w);
    vec3 r = reflect(-v, n);
    r = normalize(mix(r, n, sq(rough) * 0.35));
    float ao = lit.a;
    float so = saturate(pow(nv + ao, exp2(-16.0 * rough - 1.0)) - 1.0 + ao);
    vec4 ssr = rough < 0.62 || g4.x > 0.3 ? reflection(vUv, linearDepth(depth), rough) : vec4(0.0);
    vec3 env = probeRadiance(p, r, rough);
    if (uFlashOn > 0.0) env += giRadiance(uFlashGi, p, r);
    vec2 ab = envBrdf(rough, nv);
#ifdef OUTSIDE
    ab.y *= grazed(p, rough);
#endif
    vec3 F = f0 * ab.x + saturate(50.0 * f0.g) * ab.y;
    vec3 ms = 1.0 + f0 * (1.0 / max(ab.x + ab.y, 0.05) - 1.0);
    bool coated = (cls == CLASS_STD || cls == CLASS_COAT || cls == CLASS_ANISO || cls == CLASS_EYE) && g4.x > 0.0;
    vec3 seen = coated && g4.x > 0.3 ? env * so : ssr.rgb + env * so * (1.0 - ssr.a);
    if (cls == CLASS_HAIR) F *= 0.5;
    vec3 spec = seen * F * ms;
    if (coated) {
      float fc = g4.x * (0.04 + 0.96 * pow(1.0 - nv, 5.0));
      vec3 envc = probeRadiance(p, reflect(-v, n), 0.08) * so;
      c *= 1.0 - fc; spec = spec * (1.0 - fc) + fc * (ssr.rgb + envc * (1.0 - ssr.a));
    }
#ifdef OUTSIDE
    if (cls == CLASS_FAR) spec = vec3(0.0);
#endif
    if (uDebug == 0 && cls != CLASS_CUT) c += spec;
    if (uDebug == 8) c = seen * 0.3;
    if (uDebug == 9) { vec2 m = texelFetch(gMotion, px, 0).xy * uRes.xy; c = vec3(max(m, vec2(0.0)), max(-m.x, -m.y)) * 0.1; }
    if (uDebug == 7) c = vec3(abs(textureLod(uSsr, vUv, 0.0).a));
  }
  if (uDebug == 0) {
    // The air is marched at half resolution; pick the neighbours at this depth.
    float z = depth < 1.0 ? linearDepth(depth) : 1e4;
    vec2 size = vec2(textureSize(uAir, 0)), at = vUv * size - 0.5, f = fract(at);
    ivec2 b = ivec2(floor(at));
    vec4 sum = vec4(0.0); float w = 0.0;
    for (int k = 0; k < 4; k++) {
      ivec2 o = ivec2(k & 1, k >> 1), t = clamp(b + o, ivec2(0), ivec2(size) - 1);
      float zz = textureLod(gDepth, (vec2(t) + 0.5) / size, 0.0).r;
      float q = abs((zz < 1.0 ? linearDepth(zz) : 1e4) - z);
      float g = (o.x == 0 ? 1.0 - f.x : f.x) * (o.y == 0 ? 1.0 - f.y : f.y) * exp(-min(q, 20.0) * 4.0) + 1e-5;
      sum += texelFetch(uAir, t, 0) * g; w += g;
    }
    sum /= w;
    c = c * sum.a + sum.rgb;
    float own = paper(texelFetch(gAlbedo, px, 0).rgb);
    c *= held(uAround, vUv, lightThrough(texelFetch(uLight, px, 0).r, sum, own), log2(max(luma(c), 1e-4)), log2(own));
  }
  oColor = vec4(c, 1.0);
}
