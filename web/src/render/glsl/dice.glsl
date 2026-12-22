// Tempered glass breaks into dice. Which ones is a pure function of where the pane was struck, so a pane
// that has just crazed and the clumps it later falls into show the same cracks.
struct Dice { vec2 strike; float pitch, seed; };
vec2 diceSite(Dice d, ivec2 c, out vec3 id) {
  id = hashi(ivec3(c, int(d.seed)));
  float row = (c.y & 1) == 0 ? 0.2 : -0.2;
  vec2 q = vec2(float(c.x) + row + 0.92 * (id.x - 0.5), (float(c.y) + 0.92 * (id.y - 0.5)) * 0.94) * d.pitch - d.strike;
  return d.strike + q * (1.0 - 0.55 * exp(-length(q) / 0.09));
}
ivec2 diceAt(Dice d, vec2 p) {
  vec2 r = p - d.strike, q = r;
  for (int i = 0; i < 4; i++) q = r / (1.0 - 0.55 * exp(-length(q) / 0.09));
  q = (q + d.strike) / d.pitch;
  ivec2 c = ivec2(floor(vec2(q.x + 0.5, q.y / 0.94 + 0.5))), best = c; float near = 1e9;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec3 id; vec2 s = diceSite(d, c + ivec2(x, y), id) - p; float k = dot(s, s);
    if (k < near) { near = k; best = c + ivec2(x, y); }
  }
  return best;
}
#ifdef CULLET
/** Makes die `c` the solid at hand, `h` being half the pane's thickness. Returns how far p is from its nearest joint. */
float diceSolid(Dice d, ivec2 c, vec2 p, float h) {
  vec3 id, k; vec2 s = diceSite(d, c, id); float e = 1.0; cuts = 0; mid = vec3(s, 0.0); size = d.pitch * 0.5;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) if (x != 0 || y != 0) {
    vec2 o = diceSite(d, c + ivec2(x, y), k), n = normalize(o - s); float at = dot(0.5 * (o + s), n);
    e = min(e, at - dot(p, n));
    // Cracks run through the thickness at a slant.
    vec3 m = vec3(n, (fract(id.z + k.z) - 0.5) * 0.36); float l = length(m); face(m / l, at / l);
  }
  vec2 lean = (id.xy - 0.5) * 0.05;
  vec3 a = normalize(vec3(lean, 1.0)); face(a, h * a.z + dot(a.xy, s)); face(normalize(vec3(lean, -1.0)), h * a.z + dot(lean * a.z, s));
  return e;
}
/** The same from so far away that single dice cannot be told apart. */
vec4 diceHaze(vec3 w, vec3 v, vec3 n, float sun) {
  float nv = max(abs(dot(v, n)), 0.05), clear = 0.52 * exp(-0.35 / nv);
  vec3 all = giIrradiance(uGi, w, n) + giIrradiance(uGi, w, -n);
  if (uFlashOn > 0.0) all += giIrradiance(uFlashGi, w, n) + giIrradiance(uFlashGi, w, -n);
  vec3 L = (1.0 - clear) * (all / (2.0 * PI) * vec3(0.72, 0.80, 0.77) + uSunE * sun * (0.03 + 0.10 * pow(saturate(dot(v, uSunDir) * 0.5 + 0.5), 6.0)));
  return vec4(L, clear);
}
/** Light and how much of the background shows. `at` and `dir` in the pane's own axes, `px` the width of a pixel there. */
vec4 diceLight(Dice d, ivec2 c, vec3 at, vec3 dir, vec3 n, float h, vec4 turn, vec3 w, float sun, float px, float lying) {
  float far = saturate(px / d.pitch * 1.6 - 0.45); vec4 near = vec4(0.0), haze = near;
  if (far > 0.0) haze = diceHaze(w, qrot(turn, dir), qrot(turn, n), sun);
  if (far < 1.0) {
    float clear, joint = diceSolid(d, c, at.xy, h);
    near.rgb = cullet(at, dir, n, turn, w, sun, true, lying, clear); near.a = clear;
    if (abs(n.z) > 0.5) {
      // The rims are crushed to powder.
      float line = 0.00022 + 0.6 * px, k = 0.8 * (1.0 - smoothstep(0.0, line, joint)) * min(0.00035 / line, 1.0);
      // Beside a joint the crack that slants under the face shuts out what lies behind, or throws light back, by how it leans.
      vec3 id = hashi(ivec3(c, int(d.seed) + 5)); float slant = smoothstep(0.0016, 0.0, joint) * (0.35 + 0.65 * id.x);
      near.a *= 1.0 - 0.75 * slant; near.rgb *= 0.55 + 0.9 * id.y;
      near = mix(near, vec4(diceHaze(w, qrot(turn, dir), qrot(turn, n), sun).rgb * 1.6, 0.1), k);
    }
  }
  return mix(near, haze, far);
}
#endif
