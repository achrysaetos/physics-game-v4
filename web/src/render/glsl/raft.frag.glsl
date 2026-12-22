// A clump of dice as one box: the ray steps from die to die until it meets one that belongs to this clump.
in vec3 vWorld;
in vec3 vLocal;
flat in vec4 vQuat;
flat in vec3 vEye;
flat in vec4 vBox;
flat in vec4 vDice;
flat in vec4 vShape;
layout(location = 0) out vec4 o;
uniform sampler2D uRafts;

bool belongs(vec2 s) {
  int first = int(vShape.y), n = int(vShape.z);
  vec4 t = texelFetch(uRafts, ivec2((first + (n - 1) / 2) & 1023, (first + (n - 1) / 2) >> 10), 0);
  vec2 a = ((n - 1) & 1) == 1 ? t.zw : t.xy;
  for (int i = 0; i < n; i++) {
    if ((i & 1) == 0) t = texelFetch(uRafts, ivec2((first + i / 2) & 1023, (first + i / 2) >> 10), 0);
    vec2 b = (i & 1) == 1 ? t.zw : t.xy, e = b - a, q = s - a;
    if (e.x * q.y - e.y * q.x < 0.0) return false;
    a = b;
  }
  return true;
}
#ifdef SUN_MAP
void main() {
  Dice d = Dice(vDice.xy, vDice.z, vDice.w);
  vec3 id;
  if (!belongs(diceSite(d, diceAt(d, vLocal.xy + vBox.xy), id))) discard;
  o = vec4(gl_FragCoord.z, 0.42, 1.0, 1.0);
}
#else
uniform sampler2D gDepth;
vec3 toWorld(vec3 v) { return qrot(vec4(-vQuat.xyz, vQuat.w), v); }
void main() {
  Dice d = Dice(vDice.xy, vDice.z, vDice.w);
  vec3 dir = normalize(vLocal - vEye), at = vLocal, n = vec3(0.0);
  float h = vShape.x, t = 0.0;
  // Where this ray leaves the slab.
  float leave = abs(dir.z) > 1e-5 ? (sign(dir.z) * h - at.z) / dir.z : 1e3;
  if (abs(at.z) > h * 0.999) n = vec3(0.0, 0.0, sign(at.z));
  vec2 p = at.xy + vBox.xy;
  ivec2 c = diceAt(d, p); vec3 id; vec2 s = diceSite(d, c, id);
  bool found = false;
  for (int i = 0; i < 7; i++) {
    if (belongs(s)) { found = true; break; }
    float next = 1e3; ivec2 to = c; vec2 side = vec2(0.0);
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) if (x != 0 || y != 0) {
      vec3 k; vec2 q = diceSite(d, c + ivec2(x, y), k), e = q - s; float v = dot(dir.xy, e);
      if (v <= 1e-7) continue;
      float u = dot(0.5 * (q + s) - p, e) / v;
      if (u < next && u >= t - 1e-6) { next = u; to = c + ivec2(x, y); side = e; }
    }
    if (next > leave) break;
    t = next; c = to; s = diceSite(d, c, id); n = vec3(-normalize(side), 0.0);
  }
  if (!found) discard;
  vec3 hit = at + dir * t, w = vWorld + toWorld(dir) * t, v = normalize(w - uCam);
  float zs = texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r;
  if (zs < 1.0 && linearDepth(zs) < dot(w - uCam, uCamFwd) - 0.0015) discard;

  bool edge = abs(n.z) < 0.5;
  float px = length(w - uCam) * uProjInfo.y * 2.0 * uRes.w;
  float joint = diceJoint(d, c, hit.xy + vBox.xy);
  // Each die has slipped and tipped a little, so each catches the light its own way.
  vec3 lean = vec3((id.yz - 0.5) * 0.16, 0.0);
  vec3 nl = normalize(edge ? n + vec3(0.0, 0.0, (id.x - 0.5) * 0.5) : n + lean), nw = toWorld(nl);
  float nv = saturate(-dot(v, nw)), F = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
  float sun = sunHard(w + nw * 0.002);
  vec3 r = reflect(v, nw), inside = refract(v, nw, 0.66);
  float crack = (1.0 - smoothstep(0.0, 0.0003 + px, joint)) * (edge ? 0.3 : 0.85);
  crack = mix(crack, 0.45, saturate(px / d.pitch * 1.4 - 0.4));
  vec3 sky = giIrradiance(uGi, w, nw) / PI;
  if (uFlashOn > 0.0) sky += giIrradiance(uFlashGi, w, nw) / PI;
  // Light rattles between the walls of a die and leaves in odd directions: a few sharp glints, the rest a pale green glow.
  vec3 odd = normalize(r + (id - 0.5) * 1.2);
  vec3 glint = uSunE * sun * (pow(saturate(dot(r, uSunDir)), 260.0) * 14.0 + pow(saturate(dot(odd, uSunDir)), 90.0) * 1.1 + pow(saturate(dot(refract(v, nw, 0.72), uSunDir)), 24.0) * 0.10);
  vec3 glow = probeRadiance(w, inside, 0.15) * vec3(0.66, 0.84, 0.76) * (edge ? 0.62 : 0.40) + sky * vec3(0.26, 0.31, 0.29);
  vec3 white = sky * 0.55 + uSunE * sun * 0.09 + probeRadiance(w, odd, 0.3) * 0.3;
  vec3 L = probeRadiance(w, r, 0.06) * F + mix(glow, white, crack * 0.75) + glint;
  o = vec4(L, mix(edge ? 0.86 : 0.62, 0.96, crack));
}
#endif
