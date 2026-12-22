in vec2 vQ;
in vec3 vWorld;
flat in vec4 vLook;
flat in vec4 vBall;
flat in vec3 vSky;
layout(location = 0) out vec4 o;     // premultiplied light, opacity
uniform sampler2D gDepth;
void main() {
  int code = int(vLook.y + 0.5), kind = code & 15, mat = code >> 4; float seed = vLook.w;
  vec3 tint = kind >= GR_SMOKE ? vec3(0.72, 0.72, 0.74) : kind == GR_MIST ? vec3(0.22, 0.012, 0.008) : powder(mat);
  float z = linearDepth(texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r), here = dot(vWorld - uCam, uCamFwd);
  vec3 v = normalize(vWorld - uCam);
  float b2 = dot(vQ, vQ);
  if (kind != GR_SPARK) {
    if (b2 >= 1.0) discard;
    float half_ = sqrt(1.0 - b2) * vBall.w;
    float room = (z - here + half_) / max(2.0 * half_, 1e-5);
    if (room <= 0.0) discard;
    float reach = min(room, 1.0);
    vec3 L = vec3(0.0); float T = 1.0;
    float jitter = ign(gl_FragCoord.xy, uFrame);
    const int N = 4;
    for (int i = 0; i < N; i++) {
      float s = (float(i) + jitter) / float(N) * reach;
      vec3 p = vWorld + v * (s * 2.0 - 1.0) * half_;
      vec3 q = (p - vBall.xyz) / vBall.w;
      // Thickest in the middle and nothing at the rim, so that overlapping puffs make one cloud with no outlines.
      float f = 1.0 - min(dot(q, q), 1.0), dens = f * f;
      if (kind != GR_WISP) {
        vec3 at = q * 1.3 + seed * 61.0;
        float n = fbm(at + 0.9 * vec3(vnoise(at * 1.7 + 7.0), vnoise(at * 1.7 + 23.0), vnoise(at * 1.7 + 41.0)));
        dens *= 0.12 + 7.0 * n * n * n;
      }
      // vLook.x is the optical depth straight through the middle.
      float k = exp(-dens * vLook.x * 0.94 * 2.0 * half_ / vBall.w * reach / float(N));
      float self = exp(-vLook.x * 0.45 * f * f * (1.0 + dot(q, -uSunDir)));
      vec3 l = uSunE * sunHard(p) * self * (dustPhase(dot(v, uSunDir)) * 1.6 + 0.05) + vSky / PI * 0.92;
      if (uFlashOn > 0.0) { vec3 d = p - uFlashPos; float r = length(d); l += uFlashI / max(r * r, 0.001) * dustPhase(dot(-d / r, v)) * step(r, textureLod(uFlashDistance, d, 0.0).r + 0.02); }
      L += T * (1.0 - k) * tint * l; T *= k;
    }
    o = vec4(L, 1.0 - T);
    if (o.a < 0.002) discard;
    return;
  }
  if (here > z) discard;
  float g = exp(-6.0 * b2);
  vec3 hot = mix(vec3(1.0, 0.25, 0.04), vec3(1.0, 0.72, 0.38), saturate(vLook.z));
  o = vec4(hot * g * 30.0 * vLook.x, 0.0);
}
