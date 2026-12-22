// A piece of a broken window. Its faces go on looking like the pane they were: the same dirt, and the street behind.
in vec3 vPos;
in vec3 vLocal;
in vec3 vNormal;
in vec3 vHome;               // where this spot was in the pane, room space
in vec2 vUv;                 // and counted from the hole
in vec4 vClip;
flat in vec4 vExtra;
flat in int vLayer;
flat in vec4 vTurn;
in float vAmount;
layout(location = 0) out vec4 o;
uniform sampler2D gDepth;
#define LAYER_FACE 0         // as in layers.glsl

/** Fine cracks that run out from the hole and end in the glass: how near the closest is, in its own widths. */
float splits(vec2 q, float px) {
  float r = length(q), a = atan(q.y, q.x) / (2.0 * PI), best = 0.0;
  for (int k = 0; k < 2; k++) {
    float n = k == 0 ? 19.0 : 34.0, x = (a + 0.010 * (vnoise(vec3(q * 38.0, float(k))) - 0.5) * smoothstep(0.0, 0.05, r)) * n + float(k) * 0.4, i = mod(floor(x), n);
    vec2 h = hash33(vec3(i, float(k), 3.0)).xy;
    float off = abs(fract(x) - 0.2 - 0.6 * h.x) / n * 2.0 * PI * r, run = (k == 0 ? 0.085 : 0.034) * h.y * h.y + 0.012, w = 0.00013 + 0.55 * px;
    best = max(best, (1.0 - smoothstep(0.4 * w, w, off)) * min(1.0, 0.0006 / w) * mix(1.0, 0.35, r / run) * smoothstep(run, 0.8 * run, r));
  }
  return best;
}
void main() {
#ifdef OUTSIDE
  if (unwalled(vPos)) discard;
#endif
  float zs = texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r;
  float here = dot(vPos - uCam, uCamFwd);
  if (cutDown(vPos, 0.2)) discard;
  if (zs < 1.0 && linearDepth(zs) < here - 0.0015) discard;
  vec3 v = normalize(vPos - uCam), n = normalize(vNormal);
  float nv = saturate(-dot(v, n)), F = 0.04 + 0.96 * pow(1.0 - nv, 5.0), front = step(vHome.x, -5.5);
  float sun = sunHard(vPos + n * 0.002), px = here * uProjInfo.y * 2.0 * uRes.w;
  vec3 ambient = paneAmbient(vPos, n), white = crushedLight(v, ambient, sun, front);
  // Through the shop front there is the street, which the probes of the room know nothing of.
#ifdef OUTSIDE
  bool street = false;
#else
  bool street = front > 0.5 && zs >= 1.0;
#endif
  if (vLayer == LAYER_FACE) {
#ifdef OUTSIDE
    // The windows across the street are clean.
    if (outdoors(vHome)) {
      F = 2.0 * F / (1.0 + F);
      vec3 L = probeRadiance(vPos + n * 0.05, reflect(v, n), 0.03) * F + ambient / PI * 0.03 + uSunE * sun * pow(saturate(dot(reflect(v, n), uSunDir)), 400.0) * 40.0 * F;
      o = vec4(eased(L, 0.1 + 0.9 * F, 3.6), 0.1 + 0.9 * F); return;
    }
#endif
    vec4 film = paneFilm(vHome, front);
    float cover = 1.0 - pow(1.0 - min(film.a, 0.98), 1.0 / max(nv, 0.12)), r = length(vUv);
    vec3 env = probeRadiance(vPos, reflect(v, n), 0.05 + film.a * 0.25);
    F = 2.0 * F / (1.0 + F);
    vec3 L = dirtLight(film.rgb, vPos, v, ambient, sun, front) * cover + env * F * (1.0 - cover);
    float hide = 1.0 - (1.0 - cover) * (1.0 - F) * 0.94;
    // Round the hole the glass is bruised: flour in countless small cracks, then cracks that end in it.
    float grit = 0.6 * vnoise(vec3(vUv * 900.0, 1.0)) + 0.4 * vnoise(vec3(vUv * 2600.0, 2.0)), ray = vnoise(vec3(normalize(vUv + 1e-6) * 7.0, 4.0));
    float bruise = smoothstep(0.013 + 0.012 * ray, 0.008 + 0.006 * ray, r) * smoothstep(0.15, 0.75, grit + 0.35 * smoothstep(0.016, 0.009, r));
    float split = r < 0.11 ? splits(vUv, px) : 0.0;
    L = mix(L, white, max(0.85 * bruise, 0.75 * split)); hide = mix(hide, 0.9, max(bruise, 0.85 * split));
    o = vec4(eased(L, hide, 3.6), hide); return;
  }
  // A broken edge is a bent mirror and a bent lens in one, green where the light has come a long way through the glass.
  vec3 ripple = 0.35 * (vec3(vnoise(vLocal * 700.0), vnoise(vLocal * 700.0 + 17.0), vnoise(vLocal * 700.0 + 31.0)) - 0.5);
  vec3 bent = normalize(n + ripple), to = refract(v, bent, 0.66), glance = reflect(v, bent);
  vec3 through = street ? outside(normalize(to + 1e-4)) : probeRadiance(vPos, to, 0.1);
  vec3 L = through * vec3(0.42, 0.62, 0.53) * 0.55 + probeRadiance(vPos, glance, 0.05) * F + ambient / PI * 0.10
    + uSunE * sun * (pow(saturate(dot(glance, uSunDir)), 400.0) * 40.0 * F + pow(saturate(dot(refract(v, bent, 0.72), uSunDir)), 30.0) * 0.12);
  float crushed = vAmount * smoothstep(0.1, 0.7, 0.35 + 0.5 * vAmount - 0.5 * vnoise(vLocal * 1100.0) + 0.3 * vnoise(vLocal * 3100.0));
  float hide = mix(0.62 + 0.35 * F, 0.93, crushed);
  o = vec4(eased(mix(L, white * (0.75 + 0.35 * vnoise(vLocal * 1700.0)), 0.85 * crushed), hide, 3.6), hide);
}
