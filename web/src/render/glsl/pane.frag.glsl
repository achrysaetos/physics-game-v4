in vec3 vWorld;
in vec3 vLocal;
in vec3 vN;
flat in vec3 vNl;
flat in vec3 vHalf;
flat in vec4 vState;
flat in vec4 vInfo;
flat in vec4 vQuat;
layout(location = 0) out vec4 o;    // light, share of the background that is hidden
uniform sampler2D gDepth;
uniform float uWestCut;
uniform vec3 uSkyE;                 // exposed sky radiance
uniform samplerCube uFlashDistance;
uniform vec3 uFlashPos, uFlashI;

vec3 outside(vec3 p, vec3 v) {
  // The street as a lens focused indoors sees it: bright and soft.
  vec3 ground = (uSunE * uSunDir.y + uSkyE * 2.2) * vec3(0.30, 0.285, 0.265) / PI;
  if (v.y < -0.01) {
    float t = (p.y + 0.12) / -v.y; vec2 q = p.xz + v.xz * t;
    float road = smoothstep(-9.2, -9.8, q.x);
    vec3 c = ground * mix(1.0, 0.42, road) * (0.85 + 0.3 * vnoise(vec3(q * 0.9, 1.0)));
    c *= mix(0.6, 1.0, smoothstep(0.02, 0.10, abs(q.x + 9.5)));
    return mix(c, uSkyE * 0.55, 1.0 - exp(-t * 0.02));
  }
  return mix(uSkyE * vec3(1.15, 1.0, 0.85), uSkyE * 0.7, saturate(v.y * 1.5));
}
// Distance to the nearest crack between fragments, and the fragment's own random numbers.
vec4 dice(vec2 p) {
  vec2 i = floor(p), f = p - i, best; float d = 8.0; vec3 id;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec3 h = hashi(ivec3(i + vec2(x, y), 9)); vec2 r = vec2(x, y) + 0.12 + 0.76 * h.xy - f;
    float k = dot(r, r); if (k < d) { d = k; best = r; id = h; }
  }
  float e = 8.0;
  for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++) {
    vec3 h = hashi(ivec3(i + vec2(x, y), 9)); vec2 r = vec2(x, y) + 0.12 + 0.76 * h.xy - f;
    vec2 g = r - best; if (dot(g, g) > 1e-4) e = min(e, dot(0.5 * (r + best), normalize(g)));
  }
  return vec4(e, id);
}
void main() {
  if (vInfo.w > 0.5 && vWorld.y > uWestCut) discard;
  float zs = texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r, here = dot(vWorld - uCam, uCamFwd);
  float z = zs < 1.0 ? linearDepth(zs) : 1e4;
  if (z < here - 0.002) discard;
  vec3 v = normalize(vWorld - uCam), n = normalize(vN);
  float nv = saturate(-dot(v, n));
  bool edge = abs(vNl.z) < 0.5;
  vec3 ambient = giIrradiance(uGi, vWorld, n) + giIrradiance(uGi, vWorld, -n) * 0.5;
  if (uFlashOn > 0.0) ambient += giIrradiance(uFlashGi, vWorld, n);
  if (edge) {
    vec3 L = mix(probeRadiance(vWorld, reflect(v, n), 0.1), probeRadiance(vWorld, v, 0.3), 0.7) * vec3(0.30, 0.52, 0.42);
    o = vec4(L, 0.9); return;
  }
  vec2 q = vLocal.xy;
  float front = vInfo.y;
  float dirt = paneDirt(q, vHalf.xy, vState.w, front);
  // Streaks where someone once wiped it, and fine speckle, only in the close picture.
  float arc = vnoise(vec3(length(q - vec2(0.3, -0.9) * vHalf.xy) * 90.0, atan(q.y + 0.9 * vHalf.y, q.x) * 1.5, vState.w * 9.0));
  dirt *= 0.72 + 0.35 * arc + 0.5 * smoothstep(0.72, 0.9, vnoise(vec3(q * 420.0, vState.w)));
  dirt = saturate(dirt);
  float path = 1.0 / max(nv, 0.12);
  float cover = 1.0 - exp(-dirt * path * 0.8);
  float through = dot(uSunDir, v);        // looking toward the sun: light scattered forward by the dust
  float sun = front > 0.5 ? 1.0 : sunHard(vWorld);
  vec3 lit = uSunE * sun * (dustPhase(through) * 0.9 + 0.03) + ambient / PI * 0.38;
  if (front > 0.5) lit += uSkyE * 0.33;
  if (uFlashOn > 0.0) { vec3 d = vWorld - uFlashPos; float r = length(d); lit += uFlashI / max(r * r, 0.01) * 0.08 * step(r, textureLod(uFlashDistance, d, 0.0).r + 0.05); }
  float F = 0.04 + 0.96 * pow(1.0 - nv, 5.0); F = 2.0 * F / (1.0 + F);

  vec3 nn = n, add = vec3(0.0);
  float crushed = 0.0;
  if (vState.x > 0.5) {
    vec2 c = q - vState.yz; float r = length(c);
    if (vInfo.z > 0.5) {
      if (r < vInfo.x * 1500.0) {
        float size = mix(0.007, 0.016, smoothstep(0.02, 0.6, r));
        vec2 polar = vec2(atan(c.y, c.x) * max(r, 0.01), r);
        vec4 d = dice(q / size + vState.w * 100.0);
        float pxw = length(fwidth(q)) / size;
        float crack = mix(1.0 - smoothstep(0.0, 0.09 + pxw, d.x), 0.55, saturate(pxw * 0.9 - 0.4));
        nn = normalize(n + (d.yzw - 0.5) * 0.30);
        float glint = pow(saturate(dot(reflect(v, nn), uSunDir)), 220.0) * 30.0 + pow(saturate(dot(refract(v, -faceforward(nn, v, nn) * -1.0, 0.9), uSunDir)), 60.0) * 1.5;
        crushed = saturate(0.30 + 0.65 * crack + 0.4 * exp(-r * 60.0));
        add += uSunE * sun * glint * 0.06;
      }
    } else {
      float a = atan(c.y, c.x), k = 11.0 + floor(vState.w * 6.0);
      float ray = abs(fract(a / 6.2831853 * k + 0.35 * vnoise(vec3(r * 9.0, floor(a), vState.w * 50.0))) - 0.5) / k * 6.2831853 * r;
      float ring = abs(fract(r * 6.0 + 0.8 * vnoise(vec3(a * 2.0, 1.0, vState.w * 20.0))) - 0.5) / 6.0;
      float w = 0.0007 + length(fwidth(q)) * 0.6;
      crushed = saturate((1.0 - smoothstep(0.0, w, 0.5 / k * 6.2831853 * r - ray)) + 0.6 * step(r, 0.45) * (1.0 - smoothstep(0.0, w, 0.0833 - ring)));
      crushed = max(crushed, smoothstep(0.02, 0.012, r));
      if (r < 0.007) discard;
    }
  }
  vec3 env = probeRadiance(vWorld, reflect(v, nn), 0.05 + dirt * 0.25);
  if (uFlashOn > 0.0) env += giRadiance(uFlashGi, vWorld, reflect(v, nn));
  vec3 L = lit * cover + env * F * (1.0 - cover) + add;
  float hide = 1.0 - (1.0 - cover) * (1.0 - F) * 0.94;
  vec3 broken = (uSunE * sun * (dustPhase(through) * 0.5 + 0.05) + ambient / PI * 0.8 + (front > 0.5 ? uSkyE * 0.4 : vec3(0.0)));
  L = mix(L, broken, crushed); hide = mix(hide, 0.95, crushed);
  vec3 behind = uCam + v * (z / max(dot(v, uCamFwd), 1e-3));
  if (front > 0.5 && v.x < 0.0 && (zs >= 1.0 || behind.x < -6.45)) { L += outside(vWorld, v) * (1.0 - hide); hide = 1.0; }
  o = vec4(L, hide);
}
