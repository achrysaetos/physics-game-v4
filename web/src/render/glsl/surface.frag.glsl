#define MARK_SHADING
in vec3 vPos;
in vec3 vLocal;
in vec3 vNormal;
in vec3 vNormalLocal;
in vec2 vUv;
in vec2 vUv1;
in vec4 vClip;
in vec4 vPrevClip;
flat in ivec2 vId;
flat in vec4 vExtra;
#ifdef MORPH
in float vWrinkle;            // how far the face has creased here
#endif
#ifdef HAS_COLOR
in vec4 vColor;
#endif
#ifdef LAYERED
flat in int vLayer;
flat in vec4 vTurn;
#ifdef LIGHTMAP
in vec3 vFarLight;
#endif
in float vAmount;
in vec4 vSky;
#endif

layout(location = 0) out vec4 oAlbedo;   // sqrt(base colour), class
layout(location = 1) out vec4 oNormal;   // oct normal, roughness, metalness
layout(location = 2) out vec4 oMotion;   // uv velocity, object kind, object index
layout(location = 3) out vec4 oIndirect; // baked irradiance (exposed), 1 where baked
layout(location = 4) out vec4 oParams;   // coat | sheen | curvature, tangent angle | thickness, anisotropy, occlusion

uniform vec4 uColor;
uniform float uRough;
uniform float uMetal;
uniform float uCoat;
uniform float uSheen;
uniform float uAniso;
uniform float uNormalScale;
uniform float uDust;
uniform int uClass;
uniform float uAlphaCut;
#if defined(SKINNED) || defined(LAYERED)
uniform vec3 uSunDir;
#endif
#ifdef MAP
uniform sampler2D uMap;
#endif
#ifdef NORMALMAP
uniform sampler2D uNormalMap;
#endif
#ifdef LOOKS
uniform sampler2DArray uMaps, uNormals, uOrms, uMapsL, uNormalsL, uOrmsL;
uniform vec4 uLook[LOOKS];       // layer, 100 more in the large arrays, -1 for none; roughness, metalness, strength of the normals
uniform vec4 uLookTint[LOOKS];   // colour, coat
#endif
#ifdef ORM
uniform sampler2D uOrm;
#endif
#ifdef LIGHTMAP
uniform sampler2D uLightMap;
uniform float uLightMapScale;
#endif
#ifdef DETAIL
uniform sampler2D uDetail;   // brightness ratio / 2, normal x, normal y
uniform vec3 uDetailInfo;    // repeats per uv, strength
#endif
//BLEED
#ifdef SOFT
in vec2 vCrease;
uniform sampler2D uCrease;   // cloth pushed together along u: slopes, height
uniform vec2 uCreaseScale;   // tiles per uv
#endif
#ifdef CUT
uniform vec4 uCut;           // keep where dot(xyz, p) < w
#endif
#ifdef CUT_MAP
uniform sampler2D uCutMap;
uniform vec2 uCutScale;
#endif

#ifdef STATIC
/** The street is only there to be seen through the windows, not around a cutaway room. */
bool strayStreet(vec3 p, vec3 n) {
  vec2 inside = 0.5 * uRoom.xz;
  if (p.x > -inside.x - (n.y > 0.7 ? 0.328 : 0.335)) return false;
  float t = (-inside.x - uCam.x) / (p.x - uCam.x);
  vec3 q = mix(uCam, p, t);
  return t < 0.0 || t > 1.0 || abs(q.z) > inside.y || q.y < 0.0 || q.y > uRoom.y;
}
#endif

mat3 cotangentFrame(vec3 n, vec3 p, vec2 uv) {
  vec3 dp1 = dFdx(p), dp2 = dFdy(p);
  vec2 d1 = dFdx(uv), d2 = dFdy(uv);
  vec3 a = cross(dp2, n), b = cross(n, dp1);
  vec3 t = a * d1.x + b * d2.x, s = a * d1.y + b * d2.y;
  float m = inversesqrt(max(max(dot(t, t), dot(s, s)), 1e-20));
  return mat3(t * m, s * m, n);
}

#ifdef SOFT
/** Slope along u and v, and depth, of the creases that cloth too long for its place makes. */
vec3 creases(vec3 n, vec3 p, vec2 uv) {
  float much = length(vCrease);
  if (much < 0.003) return vec3(0.0);
  float way = 0.5 * atan(vCrease.y, vCrease.x);
  vec3 up = normalize(vec3(0.0, 1.0, 0.0) - n * n.y + vec3(1e-5)), k = cos(way) * up + sin(way) * cross(n, up);
  mat3 rest = cotangentFrame(n, p, uv);
  float turn = fract(atan(dot(k, rest[1]), dot(k, rest[0])) / PI + 1.0) * 4.0, f = fract(turn);
  vec3 sum = vec3(0.0);
  for (int i = 0; i < 2; i++) {
    float t = (floor(turn) + float(i)) * 0.25 * PI, w = i == 0 ? 1.0 - f : f;
    vec2 e = vec2(cos(t), sin(t)), at = uv * uCreaseScale;
    vec3 c = texture(uCrease, vec2(dot(at, e), dot(at, vec2(-e.y, e.x)))).rgb;
    c.xy = (c.xy - 0.5) * 3.0;
    sum += w * vec3(c.x * e + c.y * vec2(-e.y, e.x), 1.0 - c.z);
  }
  sum *= sqrt(min(much, 0.2) * 10.0) / sqrt(f * f + (1.0 - f) * (1.0 - f));
  // Cloth is too thick to crease sharply: past this slope a crease gets wider, not steeper.
  const float STEEP = 0.6;
  return vec3(sum.xy / sqrt(1.0 + dot(sum.xy, sum.xy) / (STEEP * STEEP)), sum.z);
}
#endif

void main() {
  Surf s;
  s.p = vPos;
  vec3 ng = unit(vNormal, normalize(uCam - vPos));
  bool cap = false; int cls = uClass;
#ifdef CAP
  cap = true;
#elif defined(CUT)
  if (dot(uCut.xyz, vPos) > uCut.w) discard;
#endif
#ifdef WALLED
  if (vId != ivec2(1, uInHand) && unwalled(vPos)) discard;
#elif defined(LOOSE)
  // Guns are also held over a bench, so of these only what lies on it goes.
  if (cutDown(vPos, 0.2)) discard;
#endif
#ifdef TWO_SIDED
  // A strip of hair is lit like the scalp it grows from, whichever side of it shows.
  if (!gl_FrontFacing && uClass != CLASS_HAIR) ng = -ng;
#endif
#if defined(AREA) || (defined(OUTSIDE) && !defined(STATIC))
  if (astray(vPos)) discard;
#ifdef AREA
  // Of the places round the shop only what clads its front stands so near to it.
  if (uOut < 0.5 && vPos.x > -0.5 * uRoom.x) discard;
#endif
#elif defined(OUTSIDE)
  // The street that is open stands in for the bit of one that belongs to the shop.
  if (vPos.x < -0.5 * uRoom.x - (ng.y > 0.7 ? 0.328 : 0.335)) discard;
#elif defined(STATIC)
  if (strayStreet(vPos, ng)) discard;
#endif
#if defined(OUTSIDE) && defined(STATIC) && !defined(AREA)
  cap = cap || (uOut < 0.5 && ((ng.y > 0.7 && vPos.y > uRoom.y - 0.02) || (abs(ng.x) > 0.7 && vPos.x * sign(ng.x) > 0.5 * uRoom.x - 0.006) || (abs(ng.z) > 0.7 && vPos.z * sign(ng.z) > 0.5 * uRoom.z - 0.006)));
#elif defined(STATIC) && !defined(AREA)
  // Tops of walls and whatever leans on the shell from outside or in: only a cutaway ever shows them.
  cap = cap || (vPos.x > -0.5 * uRoom.x - 0.5 && ((ng.y > 0.7 && vPos.y > uRoom.y - 0.02) || (abs(ng.x) > 0.7 && vPos.x * sign(ng.x) > 0.5 * uRoom.x - 0.006) || (abs(ng.z) > 0.7 && vPos.z * sign(ng.z) > 0.5 * uRoom.z - 0.006)));
#endif
  if (cap) cls = CLASS_CUT;
  s.n = ng;
  vec4 base = uColor;
#ifdef HAS_COLOR
  base.rgb *= vColor.rgb;
#endif
#ifdef MAP
  base *= texture(uMap, vUv);
#endif
#ifdef LOOKS
  int look = int(vColor.a * 255.0 + 0.5);
  vec4 wears = uLook[look], picture = vec4(1.0), bumps = vec4(0.5, 0.5, 1.0, 1.0), finish = vec4(1.0);
  vec2 ax = dFdx(vUv), ay = dFdy(vUv);
  if (wears.x >= 100.0) {
    vec3 at = vec3(vUv, wears.x - 100.0);
    picture = textureGrad(uMapsL, at, ax, ay); bumps = textureGrad(uNormalsL, at, ax, ay); finish = textureGrad(uOrmsL, at, ax, ay);
  } else if (wears.x >= 0.0) {
    vec3 at = vec3(vUv, wears.x);
    picture = textureGrad(uMaps, at, ax, ay); bumps = textureGrad(uNormals, at, ax, ay); finish = textureGrad(uOrms, at, ax, ay);
  }
  base.rgb *= uLookTint[look].rgb * picture.rgb;
#ifdef ALPHA
  base.a *= picture.a;
#endif
#endif
#ifdef ALPHA
  // Hashed alpha: noise turns coverage into dither that the temporal filter resolves.
  if (base.a < mix(uAlphaCut, ign(gl_FragCoord.xy, uFrame), 0.55)) discard;
#endif
#ifdef DETAIL
  vec3 fine = texture(uDetail, vUv * uDetailInfo.xy).rgb;
  base.rgb *= 1.0 + (fine.r * 2.0 - 1.0) * uDetailInfo.z;
#endif
  s.albedo = base.rgb; s.rough = uRough; s.metal = uMetal; s.ao = 1.0; s.coat = uCoat;
#ifdef LOOKS
  s.ao = finish.r; s.rough = wears.y * finish.g; s.metal = wears.z * finish.b; s.coat = uLookTint[look].a;
#endif
#ifdef ORM
  vec3 orm = texture(uOrm, vUv).rgb;
#ifdef ORM_AO
  s.ao = orm.r;
#endif
  s.rough *= orm.g; s.metal *= orm.b;
#endif
  float angle = 0.0;
#ifdef HAS_UV
  mat3 tbn = cotangentFrame(ng, vPos, vUv);
  #ifdef LOOKS
  s.n = normalize(tbn * vec3((bumps.xy * 2.0 - 1.0) * vec2(wears.w, -wears.w), bumps.z * 2.0 - 1.0));
  #endif
  #ifdef NORMALMAP
  vec3 nt = texture(uNormalMap, vUv).xyz * 2.0 - 1.0;
  #ifdef DETAIL
  nt.xy += (fine.gb - 0.5) * 2.0 * uDetailInfo.z;
  #endif
  // Green points up the picture in glTF, against v.
  nt.xy *= vec2(uNormalScale, -uNormalScale);
  #if defined(MORPH) && defined(ORM)
  // Blue holds where this face folds, up to CREASE deep; a shape opens the folds near it.
  const float CREASE = 0.0012;
  vec2 texels = vec2(textureSize(uOrm, 0)), ux = dFdx(vUv * texels), uy = dFdy(vUv * texels);
  float across = max(0.5 * (length(ux) + length(uy)), 1e-4), metres = 0.5 * (length(dFdx(vPos)) + length(dFdy(vPos))) / across;
  if (vWrinkle > 0.004) {
    float reach = 1.5 * max(across, 1.0), lod = log2(max(across, 1.0)), deep = min(orm.b * vWrinkle, 1.0);
    vec2 e = reach / texels;
    vec2 slope = vec2(textureLod(uOrm, vUv + vec2(e.x, 0.0), lod).b - textureLod(uOrm, vUv - vec2(e.x, 0.0), lod).b,
                      textureLod(uOrm, vUv + vec2(0.0, e.y), lod).b - textureLod(uOrm, vUv - vec2(0.0, e.y), lod).b);
    nt.xy += nt.z * slope * vWrinkle * CREASE / (2.0 * reach * metres);
    s.ao *= 1.0 - 0.5 * deep; s.albedo *= 1.0 - deep * vec3(0.22, 0.30, 0.32);
  }
  #endif
  #ifdef SOFT
  vec3 crease = creases(unit(vNormalLocal, vec3(1.0, 0.0, 0.0)), vLocal, vUv);
  if (uClass == CLASS_SKIN) {
    // Skin folds rounder than cloth, and blood gathers in what lies deep.
    crease.xy *= 0.32;
    s.albedo *= 1.0 - 0.25 * saturate(crease.z) * vec3(0.5, 1.0, 1.0);
  }
  nt = vec3(nt.xy - crease.xy * nt.z, nt.z);
  s.ao *= 1.0 - 0.4 * saturate(crease.z);
  #endif
  s.n = unit(tbn * nt, ng);
  #endif
#endif
#ifdef PROCEDURAL
  #ifdef LAYERED
  proceduralSurface(s, vPos, ng, vPos);
  #else
  proceduralSurface(s, vLocal, vNormalLocal, vPos);
  #endif
#endif
#ifdef LAYERED
  if (vAmount < 0.999 && vAmount < ign(gl_FragCoord.xy, uFrame)) discard;
  float pit = 1.0;
  if (vLayer != LAYER_FACE) {
    vec4 back = vec4(-vTurn.xyz, vTurn.w);
#ifdef MAP
    if (uMatId == MAT_BRICK) {
      // The picture on the wall, blurred to about a centimetre, tells brick from mortar.
      vec2 texels = vec2(textureSize(uMap, 0)); float dense = length(dFdx(vUv * texels)) / max(length(dFdx(vPos)), 1e-6);
      vec3 wall = textureLod(uMap, vUv, log2(max(0.008 * dense, 1.0))).rgb; jointed = 1.0 - smoothstep(1.16, 1.42, wall.r / max(wall.g, 1e-3));
    }
#endif
    vec3 bump = layerSurface(s, fetchCore(vExtra.x), vLayer, vLocal, vSky.w, qrot(back, ng), qrot(back, vec3(0.0, 1.0, 0.0)));
    pit = s.ao;
    // Low sun would light one side of every grain and leave the other black, as if none stood in the way of the next.
    bump *= mix(0.25, 1.0, smoothstep(0.15, 0.85, abs(dot(ng, uSunDir))));
    s.n = unit((vLayer == LAYER_DENT ? s.n : ng) + qrot(vTurn, bump), ng);
  }
  float open_ = length(vSky.xyz);
  s.ao *= open_;
#endif

#ifdef SKINNED
  // Where the sun only grazes cloth or skin, threads and pores lie in each other's shade.
  s.n = unit(mix(ng, s.n, smoothstep(0.03, 0.35, abs(dot(ng, uSunDir)))), ng);
#endif

#ifdef MARKS_WORLD
  if (!cap) { uint run = worldMarkRun(vPos); if (run != 0u && !applyMarks(run, s, vPos)) discard; }
#endif
#ifdef MARKS_BODY
  if (vExtra.x > 0.0) {
    // Marks on a body are stored in its own frame.
    Surf l = s; l.n = unit(vNormalLocal, vec3(1.0, 0.0, 0.0));
    vec3 ln = l.n;
    // Rotation local to world from the normal and the position derivatives.
    vec3 lx = dFdx(vLocal), ly = dFdy(vLocal), wx = dFdx(vPos), wy = dFdy(vPos);
    mat3 L = mat3(lx, ly, cross(lx, ly)), W = mat3(wx, wy, cross(wx, wy));
    mat3 R = W * inverse(L);
    if (!applyMarks(bodyMarkRun(vExtra.x), l, vLocal)) discard;
    if (any(greaterThan(abs(l.n - ln), vec3(1e-4)))) l.n = normalize(R * l.n); else l.n = s.n;
    s = l;
  }
#endif

  vec3 params = vec3(s.coat, 0.0, 0.0);
#ifdef BLOOD
  bleed(s, int(vExtra.y), cls == CLASS_SKIN);
#endif
#ifdef LAYERED
  // The walls of a hole shade it from the sun: they leave a cone open round the middle of the sky it sees.
  if (cls == CLASS_STD) {
    if (open_ < 0.985) params.y = 1.0 - smoothstep(-0.16, 0.16, dot(qrot(vTurn, vSky.xyz) / max(open_, 1e-3), uSunDir) - sqrt(saturate(1.0 - open_)));
    // What is too fine for the shadow map: pits and seams between grains lie in the shade of the grains.
    if (vLayer != LAYER_FACE) params.y = 1.0 - (1.0 - params.y) * smoothstep(-0.45, 0.55, dot(s.n, uSunDir) + 2.0 * pit * pit - 1.0);
  }
#endif
  float dust = 0.0;
  if (uDust > 0.0) {
    vec3 up = vNormalLocal;
#ifdef STATIC
    up = ng;
#endif
    float lie = smoothstep(0.35, 0.95, up.y);
    vec3 dp = vLocal * 9.0;
    dust = uDust * (0.12 + 0.88 * lie) * smoothstep(0.15, 0.85, 0.65 * fbm(dp) + 0.35 * vnoise(vLocal * 180.0));
    s.albedo = mix(s.albedo, vec3(0.47, 0.435, 0.385), dust);
    s.rough = mix(s.rough, 0.95, saturate(dust * 1.3)); s.metal *= 1.0 - dust; params.x *= 1.0 - dust;
  }
  if (cap) {
#ifdef CUT_MAP
    bool end = false;
  #ifdef CAP
    end = true;
  #endif
    vec2 at = (ng.y > 0.7 ? s.p.xz : s.p.zy) * uCutScale;
  #ifdef CUT_TURNED
    at = at.yx;
  #endif
    if (ng.y > 0.7 || end) s.albedo = texture(uCutMap, at).rgb;
#endif
    s.n = ng; s.rough = 0.95; s.metal = 0.0; s.ao = 1.0; params = vec3(0.0);
  }

  // Widen roughness by the normal's variation in the pixel (Tokuyoshi and Kaplanyan 2019).
  vec3 dnx = dFdx(s.n), dny = dFdy(s.n);
  float variance = 0.25 * (dot(dnx, dnx) + dot(dny, dny));
  float a = sq(s.rough);
  s.rough = sqrt(sqrt(saturate(a * a + min(2.0 * variance, 0.18))));

  if (cls == CLASS_ANISO || cls == CLASS_HAIR) {
#ifdef HAS_UV
    vec3 t = tbn[0];
#else
    vec3 t = normalize(cross(ng, abs(ng.y) < 0.9 ? vec3(0, 1, 0) : vec3(1, 0, 0)));
#endif
    mat3 b = basisFrom(s.n);
    params.y = fract(atan(dot(t, b[1]), dot(t, b[0])) / PI + 1.0);
    params.z = uAniso;
  }
  if (cls == CLASS_CLOTH) params.x = uSheen;
#ifdef HAS_UV
  if (cls == CLASS_EYE) {
    // Iris and pupil lie dry behind the cornea, which is drawn on its own. Only the white is wet here.
    float white = smoothstep(0.235, 0.265, length(vUv - 0.5));
    params.x *= white; s.rough = mix(1.0, s.rough, white);
  }
#endif
  if (cls == CLASS_SKIN) {
    params.x = saturate(length(fwidth(ng)) / max(length(fwidth(vPos)), 1e-6) * 0.01);
    params.y = uSheen;
  }

  oAlbedo = vec4(sqrt(saturate(s.albedo)), float(cls) / 255.0);
  oNormal = vec4(octEncode(s.n), clamp(s.rough, 0.045, 1.0), saturate(s.metal));
  vec2 v = (vClip.xy / vClip.w - vPrevClip.xy / vPrevClip.w) * 0.5;
  oMotion = vec4(v, float(vId.x + 16 * (vId.y >> 11)), float(vId.y & 2047));
  oIndirect = vec4(0.0);
#ifdef LIGHTMAP
  if (!cap) oIndirect = vec4(texture(uLightMap, vec2(vUv1.x, 1.0 - vUv1.y)).rgb * uLightMapScale * uExposure, 1.0);
  #ifdef LAYERED
  if (vFarLight.z > 0.004) oIndirect.rgb = mix(oIndirect.rgb, texture(uLightMap, vec2(vFarLight.x, 1.0 - vFarLight.y)).rgb * uLightMapScale * uExposure, vFarLight.z);
  // The map holds the light on the face that was hit. The next pass has to know which way that face looks.
  if (!cap) { vec2 e = floor(octEncode(qrot(vTurn, vec3(0.0, 0.0, 1.0))) * 7.0 + 7.5); oIndirect.a = 2.0 + e.x + 15.0 * e.y; }
  #endif
#endif
  oParams = vec4(params, s.ao);
}
