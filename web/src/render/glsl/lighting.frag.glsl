in vec2 vUv;
layout(location = 0) out vec4 oColor;      // diffuse light plus highlights of real lights
uniform sampler2D gAlbedo, gNormal, gIndirect, gParams, gDepth;
uniform sampler2D uAo;                     // ambient visibility, half resolution, already filtered
uniform sampler2D uOcclusion;              // soft shadows of bodies and props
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

vec3 evalLight(Pixel s, vec3 l, vec3 e, float shadow) {
  float nl = dot(s.n, l), nls = saturate(nl);
  vec3 h = normalize(l + s.v);
  float nh = saturate(dot(s.n, h)), vh = saturate(dot(s.v, h));
  vec3 diffuse = s.albedo * (1.0 - s.metal);
  if (s.cls == CLASS_SKIN) {
    vec3 w = vec3(0.42, 0.16, 0.08) * (0.35 + 0.65 * s.params.x);
    vec3 d = saturate((vec3(nl) + w) / sq2(1.0 + w));
    vec3 sh = vec3(pow(shadow, 0.62), shadow, shadow);
    float a2 = sq(sq(s.rough)), b2 = sq(sq(s.rough * 0.55));
    float spec = mix(D_GGX(a2, nh) * V_Smith(a2, s.nv, nls), D_GGX(b2, nh) * V_Smith(b2, s.nv, nls), 0.18);
    return e * (diffuse * d * sh / PI + spec * F_Schlick(vec3(0.028), vh) * nls * shadow);
  }
  if (s.cls == CLASS_HAIR) {
    mat3 b = basisFrom(s.n); float a = s.params.y * PI;
    vec3 t = b[0] * cos(a) + b[1] * sin(a);
    float tl = dot(t, l), tv = dot(t, s.v), th = dot(t, h);
    float sinTH1 = sqrt(saturate(1.0 - sq(th + 0.06))), sinTH2 = sqrt(saturate(1.0 - sq(th - 0.10)));
    float wrap = saturate((nl + 0.4) / 1.96);
    vec3 r = vec3(0.046) * pow(sinTH1, 90.0) * 0.8 + s.albedo * pow(sinTH2, 18.0) * 0.45;
    return e * shadow * (diffuse * wrap / PI + r * wrap * (0.5 + 0.5 * saturate(1.0 - tv * tv)));
  }
  if (nl <= 0.0) return vec3(0.0);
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
  vec2 ab = envBrdf(s.rough, s.nv);
  vec3 ms = 1.0 + s.f0 * (1.0 / max(ab.x + ab.y, 0.05) - 1.0);
  c += d * V_Smith(a2, s.nv, nls) * F * ms;
  if (s.cls == CLASS_CLOTH) {
    float inv = 1.0 / 0.45, sin2 = 1.0 - nh * nh;
    float ch = (2.0 + inv) * pow(max(sin2, 1e-4), inv * 0.5) / (2.0 * PI);
    c += s.params.x * mix(vec3(0.6), s.albedo, 0.5) * ch / (4.0 * (nls + s.nv - nls * s.nv) + 1e-3);
  } else if (s.params.x > 0.0) {
    float fc = s.params.x * (0.04 + 0.96 * pow(1.0 - vh, 5.0));
    c = c * (1.0 - fc) + fc * D_GGX(0.0004, nh) * V_Smith(0.0004, s.nv, nls);
  }
  return e * nls * shadow * c;
}

float contactShadow(vec3 p, vec3 n, float jitter) {
  // The last few centimetres that the shadow map's bias loses.
  float dist = 0.045, nv = max(dot(n, normalize(uCam - p)), 0.08);
  float px = length(uCam - p) * 2.0 * uProjInfo.y * uRes.w;
  float slack = 0.0006 + px * sqrt(1.0 - nv * nv) / nv;   // depth the face itself gains across a pixel
  if (slack > 0.02) return 1.0;
  vec4 a = uViewProj * vec4(p + n * 0.0015, 1.0), b = uViewProj * vec4(p + n * 0.0015 + uSunDir * dist, 1.0);
  vec3 A = a.xyz / a.w, B = b.xyz / b.w;
  for (int i = 0; i < 8; i++) {
    vec3 c = mix(A, B, (float(i) + jitter) / 8.0);
    float z = textureLod(gDepth, c.xy * 0.5 + 0.5, 0.0).r;
    float gap = linearDepth(c.z * 0.5 + 0.5) - linearDepth(z);
    if (gap > slack && gap < 0.03) return 0.0;
  }
  return 1.0;
}

// The face's own normal, from whichever neighbours lie on the same surface.
vec3 faceNormal(vec3 p, float d, vec3 fallback) {
  vec2 t = uRes.zw;
  float l = textureLod(gDepth, vUv - vec2(t.x, 0), 0.0).r, r = textureLod(gDepth, vUv + vec2(t.x, 0), 0.0).r;
  float b = textureLod(gDepth, vUv - vec2(0, t.y), 0.0).r, a = textureLod(gDepth, vUv + vec2(0, t.y), 0.0).r;
  vec3 dx = abs(l - d) < abs(r - d) ? p - worldAt(vUv - vec2(t.x, 0), l) : worldAt(vUv + vec2(t.x, 0), r) - p;
  vec3 dy = abs(b - d) < abs(a - d) ? p - worldAt(vUv - vec2(0, t.y), b) : worldAt(vUv + vec2(0, t.y), a) - p;
  vec3 n = normalize(cross(dx, dy));
  return dot(n, fallback) > 0.5 ? n : fallback;
}

void main() {
  ivec2 px = ivec2(gl_FragCoord.xy);
  float depth = texelFetch(gDepth, px, 0).r;
  if (depth >= 1.0) { oColor = vec4(uBackdrop * (0.55 + 0.9 * vUv.y), 1.0); return; }
  vec4 g0 = texelFetch(gAlbedo, px, 0), g1 = texelFetch(gNormal, px, 0), g3 = texelFetch(gIndirect, px, 0), g4 = texelFetch(gParams, px, 0);
  Pixel s;
  s.p = worldAt(vUv, depth);
  s.n = octDecode(g1.xy); s.rough = g1.z; s.metal = g1.w;
  s.albedo = g0.rgb * g0.rgb; s.cls = int(g0.a * 255.0 + 0.5);
  // The slice is a drawing, not a surface in the room: even light.
  if (s.cls == CLASS_CUT && uDebug == 0) { oColor = vec4(s.albedo * uSkyE * 0.28, 1.0); return; }
  s.v = normalize(uCam - s.p); s.nv = clamp(dot(s.n, s.v), 1e-3, 1.0);
  s.f0 = mix(vec3(0.04), s.albedo, s.metal); s.params = g4;

  float jitter = ign(gl_FragCoord.xy, uFrame);
  float nl = dot(s.n, uSunDir);
  float shadow = 0.0;
  bool wraps = s.cls == CLASS_SKIN || s.cls == CLASS_HAIR;
  if (nl > 0.0 || (wraps && nl > -0.4)) {
    vec3 face = faceNormal(s.p, depth, s.n);
    shadow = sunSoft(s.p, wraps ? normalize(s.n + uSunDir) : face, gl_FragCoord.xy, 16);
    if (shadow > 0.0) shadow *= contactShadow(s.p, face, jitter);
  }
  vec3 c = evalLight(s, uSunDir, uSunE, shadow);

  float ao = textureLod(uAo, vUv, 0.0).r * g4.w;
  float occ = textureLod(uOcclusion, vUv, 0.0).r;
  vec3 e;
  if (g3.a > 0.5) {
    // The map holds light on the flat wall; the grid says how it changes with the bump. It knows the fixed
    // room's own corners already, so the screen's occlusion only has to add what moves.
    vec3 flat3 = faceNormal(s.p, depth, s.n);
    e = g3.rgb * clamp(giIrradiance(uGi, s.p, s.n) / max(giIrradiance(uGi, s.p, flat3), vec3(1e-5)), 0.5, 2.0);
    ao = pow(ao, 0.6);
  } else e = s.p.x < OUTDOORS ? uSkyE * 0.55 * PI * (0.6 + 0.4 * s.n.y) : giIrradiance(uGi, s.p, s.n);
  vec3 flash = vec3(0.0);
  if (uFlashOn > 0.0) {
    e += giIrradiance(uFlashGi, s.p, s.n);
    vec3 d = uFlashPos - s.p; float r2 = dot(d, d), r = sqrt(r2); vec3 l = d / r;
    // A plume a few centimetres long gives a soft edge: jitter the point toward its size.
    vec3 q = (s.p + s.n * (0.004 + 0.004 * r)) - uFlashPos;
    mat3 b = basisFrom(l); float lit = 0.0;
    for (int i = 0; i < 6; i++) {
      vec2 o = vogel(i, 6, jitter * 6.283) * uFlashSize;
      vec3 to = q + b[0] * o.x + b[1] * o.y;
      lit += step(length(to), textureLod(uFlashDistance, to, 0.0).r + 0.006 + 0.004 * r);
    }
    // Light leaves the gas in all directions, a little less straight back over the gun.
    float lobe = 0.8 + 0.3 * dot(-l, uFlashDir);
    c += evalLight(s, l, uFlashI * lobe / max(r2, 0.0009), lit / 6.0);
  }
  vec3 diffuse = s.albedo * (1.0 - s.metal);
  if (s.cls == CLASS_CLOTH) diffuse *= 1.0 + 0.4 * s.params.x * pow(1.0 - s.nv, 3.0);
  c += diffuse / PI * e * aoMultiBounce(ao, diffuse) * occ;

  if (uDebug == 1) c = s.albedo * 0.5;
  else if (uDebug == 2) c = s.n * 0.25 + 0.25;
  else if (uDebug == 3) c = vec3(s.rough, s.metal, 0.0) * 0.5;
  else if (uDebug == 4) c = e / PI * 0.5;
  else if (uDebug == 5) c = vec3(ao * occ) * 0.5;
  else if (uDebug == 6) c = vec3(shadow) * 0.5;
  oColor = vec4(c, 1.0);
}
