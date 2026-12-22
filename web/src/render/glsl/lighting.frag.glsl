layout(location = 0) out vec4 oColor;      // diffuse light plus highlights of real lights; how open the place is
layout(location = 1) out float oLight;     // how bright white paper would be here
uniform sampler2D gAlbedo, gNormal, gIndirect, gParams;
uniform sampler2D uAo;                     // half resolution: ambient visibility, linear depth, normal
uniform sampler2D uOcclusion;              // half resolution: soft shadows of bodies and props
uniform sampler2D uSun;                    // how much of the sun's disc is in sight
uniform samplerCube uFlashDistance;
uniform vec3 uFlashPos;
uniform vec3 uFlashDir;
uniform vec3 uFlashI;                      // exposed intensity, averaged over the exposure
uniform float uFlashSize;
uniform vec3 uBackdrop;
uniform int uDebug;

struct Pixel {
  vec3 p, n, v, albedo, f0; float rough, metal, nv; int cls; vec4 params;
};

/** `edge` is the width in metres over which the shadow falls off here. */
vec3 evalLight(Pixel s, vec3 l, vec3 e, float shadow, float edge) {
  float nl = dot(s.n, l), nls = saturate(nl);
  vec3 h = normalize(l + s.v);
  float nh = saturate(dot(s.n, h)), vh = saturate(dot(s.v, h));
  vec3 diffuse = s.albedo * (1.0 - s.metal);
  if (s.cls == CLASS_SKIN) {
    // Light spreads 1.17 mm in skin in red, 0.34 in green, 0.18 in blue (d'Eon 2007). Round a curve that rounds off the
    // edge of the light, and it widens the edge of a shadow, which the mask holds as wide as red has it.
    vec3 k = 0.8 * vec3(0.112, 0.042, 0.026) * max(s.params.x, 0.02);
    vec3 d = 0.5 * (nl + sqrt(nl * nl + k * k)) * smoothstep(-3.0 * k, vec3(0.0), vec3(nl));
    float hard = sqrt(max(edge * edge - SKIN_BLUR * SKIN_BLUR, 1e-8));
    // Half of the red goes that far, a fifth of the green half as far, and the rest comes out where it went in.
    vec3 far = edge <= 0.0 ? vec3(shadow) : saturate(0.5 + (shadow - 0.5) * vec3(1.0, edge / length(vec2(hard, 0.0013)), edge / length(vec2(hard, 0.0004))));
    vec3 sh = vec3(dot(far, vec3(0.45, 0.2, 0.35)), dot(far.yz, vec2(0.2, 0.8)), far.z);
    float a2 = sq(sq(s.rough)), b2 = sq(sq(s.rough * 0.7));
    float spec = mix(D_GGX(a2, nh) * V_Smith(a2, s.nv, nls), D_GGX(b2, nh) * V_Smith(b2, s.nv, nls), 0.18);
    return e * (diffuse * d * sh / PI + spec * F_Schlick(vec3(0.028), vh) * nls * shadow);
  }
  if (s.cls == CLASS_HAIR) {
    mat3 b = basisFrom(s.n); float a = s.params.y * PI;
    vec3 t = b[0] * cos(a) + b[1] * sin(a);
    float tl = dot(t, l), tv = dot(t, s.v), th = dot(t, h);
    float sinTH1 = sqrt(saturate(1.0 - sq(th + 0.06))), sinTH2 = sqrt(saturate(1.0 - sq(th - 0.10)));
    float wrap = saturate((nl + 0.08) / 1.51);
    vec3 r = vec3(0.046) * pow(sinTH1, 36.0) * 0.12 + s.albedo * pow(sinTH2, 12.0) * 0.15;
    return e * shadow * (diffuse * wrap / PI + r * wrap * (0.5 + 0.5 * saturate(1.0 - tv * tv)));
  }
  // Fibres stand proud of cloth and let light through, so light goes a little way round a fold.
  if (s.cls == CLASS_CLOTH) nls = 0.5 * (nl + sqrt(nl * nl + CLOTH_WRAP * CLOTH_WRAP)) * smoothstep(-3.0 * CLOTH_WRAP, 0.0, nl);
  if (nls <= 0.0) return vec3(0.0);
  vec3 c = diffuse * burley(s.nv, nls, vh, s.rough);
  float a = sq(s.rough), a2 = a * a;
  float d;
  if (s.cls == CLASS_ANISO) {
    mat3 b = basisFrom(s.n); float ang = s.params.y * PI;
    vec3 t = b[0] * cos(ang) + b[1] * sin(ang), bt = cross(s.n, t);
    float k = sqrt(1.0 - 0.9 * s.params.z);
    d = D_Aniso(max(a / k, 0.002), max(a * k, 0.002), dot(t, h), dot(bt, h), nh);
  } else d = D_GGX(a2, nh);
  vec3 F = F_Schlick(s.f0, vh);
#ifdef OUTSIDE
  F = mix(s.f0, F, grazed(s.p, s.rough));
#endif
  vec2 ab = envBrdf(s.rough, s.nv);
  vec3 ms = 1.0 + s.f0 * (1.0 / max(ab.x + ab.y, 0.05) - 1.0);
  float gloss = min(saturate(nl) / nls, 1.0);
  c += d * V_Smith(a2, s.nv, nls) * F * ms * gloss;
  if (s.cls == CLASS_CLOTH) {
    float inv = 1.0 / 0.45, sin2 = 1.0 - nh * nh;
    float ch = (2.0 + inv) * pow(max(sin2, 1e-4), inv * 0.5) / (2.0 * PI);
    c += gloss * s.params.x * mix(vec3(0.1), s.albedo, 0.5) * ch / (4.0 * (nls + s.nv - nls * s.nv) + 1e-3);
  } else if (s.params.x > 0.0) {
    float fc = s.params.x * (0.04 + 0.96 * pow(1.0 - vh, 5.0));
    c = c * (1.0 - fc) + fc * D_GGX(0.0004, nh) * V_Smith(0.0004, s.nv, nls);
  }
  return e * nls * shadow * c;
}

/** Ambient visibility and soft shadows from the half-size texels that lie on this very surface: a sole and the shade under it are a pixel apart. */
vec2 openness(float z, vec3 n, float nv) {
  ivec2 size = textureSize(uAo, 0); vec2 at = vUv * vec2(size) - 0.75, f = fract(at); ivec2 b = ivec2(floor(at));
  float px = 2.0 * z * uProjInfo.y * uRes.w, slope = 3.0 * px * sqrt(1.0 - nv * nv) / nv;
  vec3 sum = vec3(0.0);
  for (int i = 0; i < 4; i++) {
    ivec2 o = ivec2(i & 1, i >> 1), t = clamp(b + o, ivec2(0), size - 1); vec2 g = mix(1.0 - f, f, vec2(o));
    vec4 a = texelFetch(uAo, t, 0);
    float off = max(abs(a.g - z) - slope, 0.0) / (0.004 + px);
    sum += vec3(a.r, texelFetch(uOcclusion, t, 0).r, 1.0) * (g.x * g.y * exp(-off - 6.0 * (1.0 - dot(octDecode(a.zw), n))) + 1e-5);
  }
  return sum.xy / sum.z;
}
/** The screen and the capsules measure the same bodies, each missing something: the darker one counts, never both. */
float darker(float a, float b) { float h = max(0.15 - abs(a - b), 0.0) / 0.15; return max(min(a, b) - 0.0375 * h * h, 0.0); }

/**
 * Sunlight that the body's own sunlit surfaces, up to 12 cm away, throw at this one: the walls of a fold light each other,
 * a collar lights a jaw. Only what the picture shows can give light. Returns radiance averaged over the cosine lobe.
 */
vec3 besideSun(vec3 p, vec3 n, float jitter) {
  mat3 b = basisFrom(n); vec3 sum = vec3(0.0); p += n * 0.002;
  for (int i = 0; i < 6; i++) {
    vec2 o = vogel(i, 6, jitter * 6.283); vec3 d = b * vec3(o, sqrt(1.0 - dot(o, o)));
    float t = 0.006 + 0.008 * fract(jitter * 13.0 + float(i) * 0.618);
    for (int k = 0; k < 4; k++, t *= 2.0) {
      vec4 h = uViewProj * vec4(p + d * t, 1.0); vec2 uv = h.xy / h.w * 0.5 + 0.5;
      if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) break;
      float under = linearDepth(h.z / h.w * 0.5 + 0.5) - linearDepth(textureLod(gDepth, uv, 0.0).r);
      if (under < 0.0005 || under > 0.01 + 2.0 * t) continue;
      ivec2 at = ivec2(uv * uRes.xy); vec4 a = texelFetch(gAlbedo, at, 0);
      vec3 m = octDecode(texelFetch(gNormal, at, 0).xy);
      sum += a.rgb * a.rgb * (max(dot(m, uSunDir), 0.0) * texelFetch(uSun, at, 0).r * step(dot(m, d), 0.1));
      break;
    }
  }
  return sum / 6.0 * uSunE / PI;
}

void main() {
  ivec2 px = ivec2(gl_FragCoord.xy);
  float depth = texelFetch(gDepth, px, 0).r;
#ifdef OUTSIDE
  if (depth >= 1.0 && uOut > 0.5) { vec3 v = normalize(worldAt(vUv, 0.5) - uCam), q = uCam - v * uCam.y / min(v.y, -1e-3);
    // Roads go on past the built street. The one that runs along the sun's own heading lies in its light, the others in the shade.
    oColor = vec4(distance(q, uCam) < 200.0 ? 0.08 / PI * (giIrradiance(uGi, q, vec3(0.0, 1.0, 0.0)) + uSunE * uSunDir.y * smoothstep(-32.0, -34.0, q.x) * (1.0 + 6.0 * exp(-4.0 * acos(clamp(dot(vec3(v.x, -v.y, v.z), uSunDir), -1.0, 1.0))))) : openSky(v) + sunDisc(v), 1.0); oLight = 2.0 * luma(oColor.rgb); return;
  }
#endif
  if (depth >= 1.0) { oColor = vec4(uBackdrop * (0.55 + 0.9 * vUv.y), 1.0); oLight = 2.0 * luma(oColor.rgb); return; }
  vec4 g0 = texelFetch(gAlbedo, px, 0), g1 = texelFetch(gNormal, px, 0), g3 = texelFetch(gIndirect, px, 0), g4 = texelFetch(gParams, px, 0);
  Pixel s;
  s.p = worldAt(vUv, depth);
  s.n = octDecode(g1.xy); s.rough = g1.z; s.metal = g1.w;
  s.albedo = g0.rgb * g0.rgb; s.cls = int(g0.a * 255.0 + 0.5);
#ifdef OUTSIDE
  if (s.cls == CLASS_FAR && uDebug == 0) { oColor = vec4(farLight(s.albedo), 1.0); oLight = 2.0 * luma(oColor.rgb); return; }
#endif
  if (s.cls == CLASS_CUT && uDebug == 0) {
    // The slice is a drawing, not a surface in the room: even light, dim enough to frame the picture. A stud's end that met the cut wall takes the light beside it.
    bool met = s.n.y < 0.7 && all(lessThan(abs(s.p.xz), 0.5 * uRoom.xz + mix(vec2(-0.001), vec2(0.006), step(0.7, abs(s.n.xz)))));
    vec3 e = met ? 0.6 * giIrradiance(uGi, s.p, s.n) : luma(uSkyE) * vec3(1.12, 0.98, 0.78) * PI * (0.03 + 0.04 * s.n.y);
#ifdef OUTSIDE
    if (!met) e *= 1.0 + 3.5 * uOut;
#endif
    oColor = vec4(mix(vec3(luma(s.albedo)), s.albedo, met ? 1.0 : 0.7) * e / PI, 1.0); oLight = luma(e) / PI; return;
  }
  s.v = normalize(uCam - s.p); s.nv = clamp(dot(s.n, s.v), 1e-3, 1.0);
  s.f0 = mix(vec3(0.04), s.albedo, s.metal); s.params = g4;

  float jitter = ign(gl_FragCoord.xy, uFrame);
  vec2 sun = texelFetch(uSun, px, 0).rg; float shadow = sun.r;
  if (s.cls == CLASS_STD) shadow *= 1.0 - g4.y;
  vec3 c = evalLight(s, uSunDir, uSunE, shadow, sun.g * 32.0 * uProjInfo.y * dot(s.p - uCam, uCamFwd) * uRes.w);

  vec2 open = openness(linearDepth(depth), s.n, s.nv); float ao = open.x * g4.w, whole = darker(ao, open.y);
  vec3 e;
  if (g3.a > 0.5) {
    // The map holds light on the flat wall; the grid says how it changes with the bump. It knows the fixed
    // room's own corners already, so the screen's occlusion only has to add what moves.
    float code = g3.a - 2.0;
    vec3 flat3 = code < -0.5 ? faceNormal(s.p, depth, s.n) : octDecode(vec2(mod(code, 15.0), floor(code / 15.0)) / 7.0 - 1.0);
    vec3 turn = clamp(giIrradiance(uGi, s.p, s.n) / max(giIrradiance(uGi, s.p, flat3), vec3(1e-5)), 0.5, 2.0);
    // Down in a hole light has bounced off grey walls before it gets there, and no longer has the colour of one side of the room.
    if (code > -0.5) turn = mix(vec3(luma(turn)), turn, 0.35);
    e = g3.rgb * turn;
#ifdef OUTSIDE
  } else e = giIrradiance(uGi, s.p, s.n);
#else
  } else e = s.p.x < OUTDOORS ? uSkyE * 0.55 * PI * (0.6 + 0.4 * s.n.y) : giIrradiance(uGi, s.p, s.n);
#endif
  vec3 direct = uSunE * (shadow * max(dot(s.n, uSunDir), 0.0));
  if (uFlashOn > 0.0) {
    e += giIrradiance(uFlashGi, s.p, s.n);
#ifdef OUTSIDE
    // Outdoors only the ground under the flash throws anything back.
    if (outdoors(s.p) && s.p.y > 0.0) {
      vec3 g = vec3(uFlashPos.x, 0.0, uFlashPos.z) - s.p; float far2 = dot(g, g) + sq(uFlashPos.y), far = sqrt(far2);
      e += uFlashI * 0.3 * max(dot(s.n, g) / far, 0.1) * (s.p.y / far) / far2;
    }
#endif
    vec3 d = uFlashPos - s.p; float r2 = dot(d, d), r = sqrt(r2); vec3 l = d / r;
    // The gas is centimetres across, so its shadows have soft edges. The light is gone before other frames could smooth
    // out noise: where the first taps do not agree, many more settle it.
    vec3 q = s.p + s.n * (0.0025 + 0.004 * r) - uFlashPos;
    mat3 b = basisFrom(l); float lit = 0.0, taps = 0.0, slack = 0.004 + 0.004 * r;
    int more = 2 * uEffort.z;
    for (int i = 0; i < 8 + more; i++) {
      if (i == 8 && (lit < 0.5 || lit > 7.5)) break;
      vec2 o = (i < 8 ? vogel(i, 8, jitter * 6.283) : vogel(i - 8, more, jitter * 6.283)) * uFlashSize;
      vec3 to = q + b[0] * o.x + b[1] * o.y;
      lit += smoothstep(-slack, 0.5 * slack, textureLod(uFlashDistance, to, 0.0).r - length(to)); taps++;
    }
    lit /= taps;
    // Light leaves the gas in all directions, a little less straight back over the gun.
    float lobe = 0.8 + 0.3 * dot(-l, uFlashDir);
    c += evalLight(s, l, uFlashI * lobe / max(r2, 0.0009), lit, uFlashSize * 0.5);
    direct += uFlashI * (lobe / max(r2, 0.0009) * lit * max(dot(s.n, l), 0.0));
  }
  vec3 diffuse = s.albedo * (1.0 - s.metal);
  if (s.cls == CLASS_CLOTH) diffuse *= 1.0 + 0.4 * s.params.x * pow(1.0 - s.nv, 3.0);
  c += diffuse / PI * e * aoMultiBounce(whole, diffuse);
  if (s.cls == CLASS_CLOTH || s.cls == CLASS_SKIN) {
    float dark = 1.0 - shadow * smoothstep(0.1, 0.4, dot(s.n, uSunDir));
    if (dark > 0.02) c += diffuse * dark * besideSun(s.p, s.n, jitter);
  }

  if (uDebug == 1) c = s.albedo * 0.5;
  else if (uDebug == 2) c = s.n * 0.25 + 0.25;
  else if (uDebug == 3) c = vec3(s.rough, s.metal, 0.0) * 0.5;
  else if (uDebug == 4) c = e / PI * 0.5;
  else if (uDebug == 5) c = vec3(whole) * 0.5;
  else if (uDebug == 6) c = vec3(shadow) * 0.5;
  oColor = vec4(c, whole); oLight = luma(direct + e * whole) / PI;
}
