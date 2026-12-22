in vec3 vWorld;
in vec3 vLocal;
in vec3 vN;
flat in vec3 vNl;
flat in vec3 vHalf;
flat in vec4 vState;
flat in vec4 vInfo;
flat in vec2 vDice;
flat in vec4 vQuat;
layout(location = 0) out vec4 o;    // light, share of the background that is hidden
uniform sampler2D gDepth;
uniform float uWestCut;
#ifdef OUTSIDE
// Each side of the shop front mirrors what lies on that side of it.
#define HERE (vWorld + n * 0.3)
#else
#define HERE vWorld
#endif
void main() {
  if (vInfo.w > 0.5 && vWorld.y > uWestCut) discard;
#ifdef OUTSIDE
  if (uOut > 0.5 && unwalled(vWorld)) discard;
#endif
  float zs = texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r, here = dot(vWorld - uCam, uCamFwd);
  float z = zs < 1.0 ? linearDepth(zs) : 1e4;
  if (z < here - 0.002) discard;
  vec3 v = normalize(vWorld - uCam), n = normalize(vN);
  float nv = saturate(-dot(v, n));
  bool edge = abs(vNl.z) < 0.5;
  // The glass is gone: only the street is left, and the shards hang in front of it.
#ifdef OUTSIDE
  if (vState.x > 1.5) { if (edge || zs < 1.0 || vWorld.x > uCam.x) discard; o = vec4(openSky(v), 1.0); return; }
#else
  if (vState.x > 1.5) { if (edge || zs < 1.0) discard; o = vec4(outside(v), 1.0); return; }
#endif
  vec3 ambient = paneAmbient(vWorld, n);
  if (edge) {
    vec3 L = mix(probeRadiance(vWorld, reflect(v, n), 0.1), probeRadiance(vWorld, v, 0.3), 0.7) * vec3(0.30, 0.52, 0.42);
    o = vec4(L, 0.9); return;
  }
  vec2 q = vLocal.xy;
  float front = vInfo.y;
  vec4 film = paneFilm(vWorld, front);
  float path = 1.0 / max(nv, 0.12), dirt = min(film.a, 0.98), cover = 1.0 - pow(1.0 - dirt, path);
#ifdef OUTSIDE
  float sun = sunHard(front > 0.5 ? vWorld - vec3(0.3, 0.0, 0.0) : vWorld);
#else
  float sun = front > 0.5 ? 1.0 : sunHard(vWorld);
#endif
  vec3 lit = dirtLight(film.rgb, vWorld, v, ambient, sun, front);
  float F = 0.04 + 0.96 * pow(1.0 - nv, 5.0); F = 2.0 * F / (1.0 + F);

  float crushed = 0.0; vec4 crazed = vec4(-1.0);
  if (vState.x > 0.5) {
    vec2 c = q - vState.yz; float r = length(c);
    if (vInfo.z > 0.5) {
      if (r < vInfo.x * 1500.0) {
        Dice d = Dice(vState.yz, vDice.x, vDice.y);
        crazed = diceLight(d, diceAt(d, q), vLocal, qrot(vec4(-vQuat.xyz, vQuat.w), v), vNl, vHalf.z, vQuat, vWorld, sun, here * uProjInfo.y * 2.0 * uRes.w, 0.0);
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
  vec3 env = probeRadiance(HERE, reflect(v, n), 0.05 + dirt * 0.25);
  if (uFlashOn > 0.0) env += giRadiance(uFlashGi, vWorld, reflect(v, n));
  vec3 L = lit * cover + env * F * (1.0 - cover);
  float hide = 1.0 - (1.0 - cover) * (1.0 - F) * 0.94;
  L = mix(L, crushedLight(v, ambient, sun, front), crushed); hide = mix(hide, 0.95, crushed);
  if (crazed.a >= 0.0) { L = lit * cover + crazed.rgb * (1.0 - cover); hide = 1.0 - (1.0 - cover) * crazed.a; }
#ifdef OUTSIDE
  if (zs >= 1.0 && vWorld.x < uCam.x) { L += openSky(v) * (1.0 - hide); hide = 1.0; }
#else
  if (front > 0.5 && zs >= 1.0) { L += outside(v) * (1.0 - hide); hide = 1.0; }
#endif
  o = vec4(eased(L, hide, 3.6), hide);
}
