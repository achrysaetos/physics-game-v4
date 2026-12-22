// Chips, splinters, single dice and drops of blood: solids too many and too small to be meshes. Each carries the
// shadow it casts on whatever it lies on.
in vec3 vWorld;
flat in vec4 vLook;
flat in vec4 vBall;
flat in vec4 vTurn;
flat in vec3 vSun;
layout(location = 0) out vec4 o;     // premultiplied light, opacity
uniform sampler2D gDepth;
uniform samplerCube uFlashDistance;
uniform vec3 uFlashPos, uFlashI;

/** Cuts the solid out of a cube of half-width 1. */
void shape(int kind, bool glassy, float seed) {
  vec3 h = hashi(ivec3(int(seed * 65535.0), 3, 5)), g = hashi(ivec3(int(seed * 65535.0), 17, 9));
  if (glassy) {
    float turn = h.x * 6.28; int n = h.y < 0.3 ? 4 : h.y < 0.8 ? 5 : 6;
    for (int i = 0; i < n; i++) {
      vec3 k = hashi(ivec3(int(seed * 65535.0), 31, i)); float a = turn + (float(i) + 0.55 * (k.x - 0.5)) * 6.2831853 / float(n);
      face(normalize(vec3(cos(a), sin(a), 0.3 * (k.y - 0.5))), 0.62 + 0.26 * k.z);
    }
    face(vec3(0.0, 0.0, 1.0), 0.72); face(vec3(0.0, 0.0, -1.0), 0.72);
    return;
  }
  vec3 half_ = kind == GR_FIBRE ? vec3(0.95, 0.035, 0.03) : kind == GR_SPLINTER ? vec3(0.95, 0.07 + 0.09 * h.y, 0.04 + 0.05 * h.z) : vec3(0.72, 0.5 + 0.2 * h.y, 0.3 + 0.3 * h.z);
  float slant = kind == GR_CRUMB ? 0.5 : 0.10;
  for (int i = 0; i < 6; i++) {
    vec3 k = hashi(ivec3(int(seed * 65535.0), 41, i)) - 0.5, n = vec3(0.0); n[i >> 1] = (i & 1) == 0 ? 1.0 : -1.0;
    face(normalize(n + k * slant * (i < 2 ? 1.0 : half_.x)), half_[i >> 1]);
  }
  if (kind == GR_CRUMB) for (int i = 0; i < 4; i++) {
    vec3 k = normalize(hashi(ivec3(int(seed * 65535.0), 53, i)) - 0.5 + 1e-4);
    face(k, dot(abs(k), half_) * (0.52 + 0.2 * g.x));
  }
}

void main() {
  int code = int(vLook.y + 0.5), kind = code & 15, mat = code >> 4; float seed = vLook.w, r = vBall.w;
  bool glassy = mat == MAT_GLASS_T || mat == MAT_GLASS_A, drop = kind == GR_MIST;
  vec3 v = normalize(vWorld - uCam), from = uCam - vBall.xyz;
  float depth = texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r, z = linearDepth(depth);
  vec4 back = vec4(-vTurn.xyz, vTurn.w);
  from += v * (dot(vWorld - uCam, v) - 2.0 * r);
  vec3 at, dir, n; float t = -1.0; int side = 0;
  if (drop) {
    float b = dot(from, v), c = dot(from, from) - sq(r * 0.8), e = b * b - c;
    if (e > 0.0) { t = -b - sqrt(e); n = normalize(from + v * t); }
  } else {
    shape(kind, glassy, seed);
    at = qrot(back, from) / r; dir = qrot(back, v);
    t = enter(at, dir, side);
    if (t >= 0.0) { at += dir * t; t *= r; n = qrot(vTurn, cut[side].xyz); }
  }
  vec3 w = vBall.xyz + from + v * t;
  if (t < 0.0 || dot(w - uCam, uCamFwd) > z) {
    // Beside it: what lies there loses the sun behind it, and the light of the room close to it.
    if (depth >= 1.0) discard;
    vec3 q = uCam + v * (z / dot(v, uCamFwd)) - vBall.xyz;
    float body = r * (kind == GR_CRUMB || drop ? 0.55 : 0.3), a = dot(q, -uSunDir), off = length(q + uSunDir * a);
    float shade = vSun.y > 0.0 && a > 0.0 ? (1.0 - smoothstep(body * 0.75, body * 1.15 + a * 0.02, off)) * (1.0 - smoothstep(0.6, 1.0, a / vSun.y)) * 0.72 * vSun.x * (glassy ? 0.5 : 1.0) : 0.0;
    float close = 0.55 * sq(body) / max(dot(q, q), sq(body)) * (1.0 - smoothstep(1.0, 1.7, length(q) / r)) * (glassy ? 0.6 : 1.0);
    float a1 = 1.0 - (1.0 - shade) * (1.0 - close);
    if (a1 < 0.004) discard;
    o = vec4(0.0, 0.0, 0.0, a1 * vSun.z); return;
  }
  if (glassy) {
    float clear; vec3 L = cullet(at, dir, cut[side].xyz, vTurn, w, vSun.x, false, 1.0 - smoothstep(3.0, 7.0, (z - dot(w - uCam, uCamFwd)) / r), clear);
    o = vec4(eased(L, 1.0 - clear, 3.6), 1.0 - clear) * vSun.z; return;
  }
  vec3 tint = drop ? vec3(0.12, 0.004, 0.003) : powder(mat) * (0.62 + 0.3 * hashi(ivec3(int(seed * 65535.0), 7, 1)).x) * (0.85 + 0.3 * vnoise((at + seed * 40.0) * 5.0));
  if (!drop) n = normalize(n + 0.35 * (vec3(vnoise(at * 7.0 + 3.0), vnoise(at * 7.0 + 19.0), vnoise(at * 7.0 + 37.0)) - 0.5));
  vec3 e = giIrradiance(uGi, w, n) * (0.75 + 0.25 * n.y) + uSunE * vSun.x * saturate(dot(n, uSunDir));
  if (uFlashOn > 0.0) {
    vec3 d = uFlashPos - w; float l = length(d);
    e += giIrradiance(uFlashGi, w, n) + uFlashI / max(l * l, 0.001) * saturate(dot(n, d) / l) * step(l, textureLod(uFlashDistance, -d, 0.0).r + 0.02);
  }
  vec3 L = tint / PI * e;
  if (drop) L += fresnelGlass(saturate(-dot(v, n)), 1.35) * seenAlong(w, reflect(v, n), vSun.x);
  o = vec4(eased(L, 0.4, 3.6), 1.0) * vSun.z;
}
