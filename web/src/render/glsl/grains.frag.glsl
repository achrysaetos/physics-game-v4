in vec2 vQ;
in vec3 vWorld;
flat in vec4 vLook;
flat in vec4 vBall;
flat in vec3 vSky;
layout(location = 0) out vec4 o;     // premultiplied light, opacity
uniform sampler2D gDepth;
#define GR_DUST 0
#define GR_CRUMB 1
#define GR_SPLINTER 2
#define GR_SPARK 3
#define GR_FIBRE 4
#define GR_MIST 5
#define GR_SMOKE 6
/** Fresh powder of a material: paler than the material, because every grain scatters. */
vec3 powder(int mat) {
  switch (mat) {
    case MAT_BRICK: return vec3(0.62, 0.34, 0.24);
    case MAT_PLASTER: return vec3(0.76, 0.73, 0.67);
    case MAT_DRYWALL: return vec3(0.80, 0.785, 0.75);
    case MAT_PINE: case MAT_PLY: return vec3(0.68, 0.51, 0.32);
    case MAT_TILE: return vec3(0.72, 0.60, 0.51);
    case MAT_CARD: return vec3(0.55, 0.42, 0.28);
    case MAT_CLOTH: return vec3(0.42, 0.42, 0.45);
    case MAT_SKIN: return vec3(0.22, 0.012, 0.008);
    case MAT_KEVLAR: return vec3(0.62, 0.52, 0.20);
    case MAT_WOOL: return vec3(0.60, 0.51, 0.30);
    case MAT_RUBBER: case MAT_SOLE: case MAT_POLYMER: return vec3(0.10);
    case MAT_STEEL: case MAT_ALU: return vec3(0.34, 0.33, 0.32);
    case MAT_BRASS: case MAT_COPPER: return vec3(0.62, 0.40, 0.24);
    case MAT_LEAD: return vec3(0.22, 0.22, 0.24);
    case MAT_GLASS_T: case MAT_GLASS_A: return vec3(0.72, 0.78, 0.76);
  }
  return vec3(0.60, 0.575, 0.53);
}
void main() {
  int code = int(vLook.y + 0.5), kind = code & 15, mat = code >> 4; float seed = vLook.w;
  vec3 tint = kind == GR_SMOKE ? vec3(0.72, 0.72, 0.74) : kind == GR_MIST ? vec3(0.22, 0.012, 0.008) : powder(mat);
  float z = linearDepth(texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r), here = dot(vWorld - uCam, uCamFwd);
  vec3 v = normalize(vWorld - uCam);
  float b2 = dot(vQ, vQ);
  if (kind == GR_DUST || kind == GR_SMOKE || (kind == GR_MIST && vBall.w > 0.004)) {
    if (b2 >= 1.0) discard;
    float half_ = sqrt(1.0 - b2) * vBall.w;
    float room = (z - here + half_) / max(2.0 * half_, 1e-5);
    if (room <= 0.0) discard;
    float reach = min(room, 1.0), tau = 0.0;
    vec3 L = vec3(0.0); float T = 1.0;
    float jitter = ign(gl_FragCoord.xy, uFrame);
    const int N = 4;
    for (int i = 0; i < N; i++) {
      float s = (float(i) + jitter) / float(N) * reach;
      vec3 p = vWorld + v * (s * 2.0 - 1.0) * half_;
      vec3 q = (p - vBall.xyz) / vBall.w;
      // Threads take their noise from the room, so neighbouring beads agree and read as one ribbon.
      float n = kind == GR_SMOKE ? fbm(p * 70.0 + vec3(seed * 61.0, -uTime * 9.0, 0.0)) : fbm(q * 1.7 + seed * 61.0 + vec3(0.0, -uTime * 0.15, 0.0));
      float edge = 1.0 - smoothstep(0.35, 1.0, length(q) + (n - 0.5) * 0.9);
      float dens = edge * (0.35 + 1.3 * n);
      float k = exp(-dens * vLook.x * 3.2 * 2.0 * half_ / vBall.w * reach / float(N));
      float self = exp(-vLook.x * 1.6 * max(0.0, dot(q, -uSunDir) + 0.6) * edge);
      vec3 l = uSunE * sunHard(p) * self * (dustPhase(dot(v, uSunDir)) * 1.6 + 0.05) + vSky / PI * 0.92;
      if (uFlashOn > 0.0) { vec3 d = p - uFlashPos; float r = length(d); l += uFlashI / max(r * r, 0.001) * dustPhase(dot(-d / r, v)) * step(r, textureLod(uFlashDistance, d, 0.0).r + 0.02); }
      L += T * (1.0 - k) * tint * l; T *= k;
    }
    o = vec4(L, 1.0 - T);
    if (o.a < 0.002) discard;
    return;
  }
  if (here > z) discard;
  if (kind == GR_SPARK) {
    float g = exp(-6.0 * b2);
    vec3 hot = mix(vec3(1.0, 0.25, 0.04), vec3(1.0, 0.72, 0.38), saturate(vLook.z));
    o = vec4(hot * g * 30.0 * vLook.x, 0.0); return;
  }
  // Chips: a little broken plate, turned by its seed.
  vec3 h = hashi(ivec3(int(seed * 65535.0), 3, 5));
  float a = atan(vQ.y, vQ.x), r = 0.55 + 0.4 * vnoise(vec3(cos(a) * 1.6, sin(a) * 1.6, seed * 91.0));
  if (kind == GR_SPLINTER || kind == GR_FIBRE) { vec2 q = mat2(cos(h.x * 6.28), sin(h.x * 6.28), -sin(h.x * 6.28), cos(h.x * 6.28)) * vQ; if (abs(q.x) > 0.9 || abs(q.y) > (kind == GR_FIBRE ? 0.03 : 0.12 + 0.1 * h.y)) discard; }
  else if (b2 > r * r) discard;
  vec3 n = normalize(-v + (h - 0.5) * 1.4);
  bool glassy = mat == MAT_GLASS_T || mat == MAT_GLASS_A;
  vec3 c = glassy ? vec3(0.55, 0.62, 0.60) : tint * (kind == GR_MIST ? 1.0 : 0.72 + 0.3 * h.z);
  float sun = sunHard(vBall.xyz);
  vec3 l = uSunE * sun * saturate(dot(n, uSunDir)) + vSky;
  if (glassy || kind == GR_MIST) l += uSunE * sun * pow(saturate(dot(reflect(v, n), uSunDir)), 60.0) * 20.0;
  o = vec4(c / PI * l, 1.0);
}
