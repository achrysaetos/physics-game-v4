in vec2 vQ;
in vec3 vWorld;
flat in vec4 vLook;
flat in vec4 vBall;
flat in vec3 vSky;
layout(location = 0) out vec4 o;     // premultiplied light, opacity
uniform sampler2D gDepth;
vec3 dustColor(int kind) {
  if (kind == 1) return vec3(0.72, 0.72, 0.74);
  if (kind == 4) return vec3(0.78, 0.76, 0.72);
  if (kind == 3) return vec3(0.62, 0.46, 0.28);
  if (kind == 6) return vec3(0.22, 0.012, 0.008);
  return vec3(0.56, 0.52, 0.46);
}
void main() {
  int kind = int(vLook.y + 0.5); float seed = vLook.w;
  float z = linearDepth(texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r), here = dot(vWorld - uCam, uCamFwd);
  vec3 v = normalize(vWorld - uCam);
  float b2 = dot(vQ, vQ);
  if (kind == 0 || kind == 1 || kind == 4 || (kind == 6 && vBall.w > 0.01)) {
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
      float n = fbm(q * 1.7 + seed * 61.0 + vec3(0.0, -uTime * 0.15, 0.0));
      float edge = 1.0 - smoothstep(0.35, 1.0, length(q) + (n - 0.5) * 0.9);
      float dens = edge * (0.35 + 1.3 * n);
      float k = exp(-dens * vLook.x * 3.2 * 2.0 * half_ / vBall.w * reach / float(N));
      float self = exp(-vLook.x * 1.6 * max(0.0, dot(q, -uSunDir) + 0.6) * edge);
      vec3 c = dustColor(kind);
      vec3 l = uSunE * sunHard(p) * self * (dustPhase(dot(v, uSunDir)) * 1.6 + 0.05) + vSky / (4.0 * PI) * 1.4;
      if (uFlashOn > 0.0) { vec3 d = p - uFlashPos; float r = length(d); l += uFlashI / max(r * r, 0.001) * dustPhase(dot(-d / r, v)) * step(r, textureLod(uFlashDistance, d, 0.0).r + 0.02); }
      L += T * (1.0 - k) * c * l; T *= k;
    }
    o = vec4(L, 1.0 - T);
    if (o.a < 0.002) discard;
    return;
  }
  if (here > z) discard;
  if (kind == 7) {
    float g = exp(-6.0 * b2);
    vec3 hot = mix(vec3(1.0, 0.25, 0.04), vec3(1.0, 0.72, 0.38), saturate(vLook.z));
    o = vec4(hot * g * 30.0 * vLook.x, 0.0); return;
  }
  // Chips: a little broken plate, turned by its seed.
  vec3 h = hashi(ivec3(int(seed * 65535.0), 3, 5));
  float a = atan(vQ.y, vQ.x), r = 0.55 + 0.4 * vnoise(vec3(cos(a) * 1.6, sin(a) * 1.6, seed * 91.0));
  if (kind == 3) { vec2 q = mat2(cos(h.x * 6.28), sin(h.x * 6.28), -sin(h.x * 6.28), cos(h.x * 6.28)) * vQ; if (abs(q.x) > 0.9 || abs(q.y) > 0.16 + 0.1 * h.y) discard; }
  else if (b2 > r * r) discard;
  vec3 n = normalize(-v + (h - 0.5) * 1.4);
  vec3 c = kind == 5 ? vec3(0.55, 0.62, 0.60) : dustColor(kind == 2 ? 0 : kind);
  vec3 l = uSunE * sunHard(vBall.xyz) * saturate(dot(n, uSunDir)) + vSky;
  if (kind == 5) l += uSunE * sunHard(vBall.xyz) * pow(saturate(dot(reflect(v, n), uSunDir)), 60.0) * 20.0;
  o = vec4(c / PI * l, 1.0);
}
