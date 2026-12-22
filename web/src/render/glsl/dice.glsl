// Tempered glass breaks into dice. Which ones is a pure function of where the pane was struck, so a pane
// that has just crazed and the clumps it later falls into show the same cracks.
struct Dice { vec2 strike; float pitch, seed; };
vec2 diceSite(Dice d, ivec2 c, out vec3 id) {
  id = hashi(ivec3(c, int(d.seed)));
  float row = (c.y & 1) == 0 ? 0.25 : -0.25;
  vec2 q = vec2(float(c.x) + row + 0.62 * (id.x - 0.5), (float(c.y) + 0.62 * (id.y - 0.5)) * 0.92) * d.pitch - d.strike;
  return d.strike + q * (1.0 - 0.55 * exp(-length(q) / 0.09));
}
ivec2 diceAt(Dice d, vec2 p) {
  vec2 r = p - d.strike, q = r;
  for (int i = 0; i < 4; i++) q = r / (1.0 - 0.55 * exp(-length(q) / 0.09));
  q = (q + d.strike) / d.pitch;
  ivec2 c = ivec2(floor(vec2(q.x + 0.5, q.y / 0.92 + 0.5))), best = c; float near = 1e9;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    vec3 id; vec2 s = diceSite(d, c + ivec2(x, y), id) - p; float k = dot(s, s);
    if (k < near) { near = k; best = c + ivec2(x, y); }
  }
  return best;
}
/** Distance from p to the nearest joint of the die `c`. */
float diceJoint(Dice d, ivec2 c, vec2 p) {
  vec3 id; vec2 s = diceSite(d, c, id); float e = 1.0;
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) if (x != 0 || y != 0) {
    vec2 o = diceSite(d, c + ivec2(x, y), id), n = o - s; e = min(e, dot(0.5 * (o + s) - p, n) / max(length(n), 1e-6));
  }
  return e;
}
