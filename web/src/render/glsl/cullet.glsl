// Light inside a small convex solid with flat faces: one die of tempered glass, a chip, a crumb of plaster.
vec4 cut[12];   // outward normal, distance from the origin
int cuts = 0;
vec3 mid = vec3(0.0); float size = 1.0;   // its middle and half-width
void face(vec3 n, float d) { cut[cuts++] = vec4(n, d); }

/** Where a ray enters: the distance, or -1. `side` is the face it meets. */
float enter(vec3 at, vec3 dir, out int side) {
  float a = -1e9, b = 1e9; side = 0;
  for (int i = 0; i < cuts; i++) {
    float nd = dot(cut[i].xyz, dir), h = cut[i].w - dot(cut[i].xyz, at);
    if (abs(nd) < 1e-7) { if (h < 0.0) return -1.0; continue; }
    float t = h / nd;
    if (nd < 0.0) { if (t > a) { a = t; side = i; } } else b = min(b, t);
  }
  return a < b && b > 0.0 ? max(a, 0.0) : -1.0;
}

float fresnelGlass(float c, float eta) {      // eta: index behind the face over the index before it
  float g = eta * eta - 1.0 + c * c;
  if (g <= 0.0) return 1.0;
  g = sqrt(g);
  float a = (g - c) / (g + c), b = (c * (g + c) - 1.0) / (c * (g - c) + 1.0);
  return min(0.5 * a * a * (1.0 + b * b), 1.0);
}
vec3 seenAlong(vec3 w, vec3 d, float sun) {
  vec3 c = probeRadiance(w, d, 0.12) + uSunE * sun * 20.0 * pow(saturate(dot(d, uSunDir)), 125.0);
  if (uFlashOn > 0.0) c += giRadiance(uFlashGi, w, d);
  return c;
}
/**
 * What a die shows to a ray that meets it at `at` on a face with normal `n`. `turn` takes its own axes to the room's.
 * `clear` is how much of what lies straight behind is seen. A `packed` die still touches its neighbours, so that
 * light leaving through its sides goes on into them. `lying` is 1 where it rests on something: then what it shows below is the spot behind it.
 */
vec3 cullet(vec3 at, vec3 dir, vec3 n, vec4 turn, vec3 w, float sun, bool packed, float lying, out float clear) {
  float c = saturate(-dot(dir, n)), F = fresnelGlass(c, 1.52), T = 1.0 - F, path = 0.0;
  vec3 L = F * seenAlong(w, qrot(turn, reflect(dir, n)), sun), d = refract(dir, n, 1.0 / 1.52), p = at;
  clear = 0.0;
  for (int k = 0; k < 4; k++) {
    float t = 1e9; vec4 out_ = vec4(-d, 0.0);
    for (int i = 0; i < cuts; i++) {
      float nd = dot(cut[i].xyz, d); if (nd < 1e-4) continue;
      float s = (cut[i].w - dot(cut[i].xyz, p)) / nd;
      if (s < t) { t = max(s, 0.0); out_ = cut[i]; }
    }
    p += d * t; path += t;
    float R = fresnelGlass(dot(d, out_.xyz), 1.0 / 1.52);
    if (R < 0.999) {
      // Broken faces are rippled, so each shows a piece of the room and not a flat colour.
      vec3 bent = normalize(out_.xyz + (p - mid) / size * 0.11 + 0.10 * (vec3(vnoise(p / size * 3.0 + 5.0), vnoise(p / size * 3.0 + 27.0), vnoise(p / size * 3.0 + 51.0)) - 0.5));
      vec3 away = refract(d, -bent, 1.52); if (dot(away, away) < 0.5) away = refract(d, -out_.xyz, 1.52);
      // Glass is a little green, and dust from the breaking clings to every face.
      float pass_ = T * (1.0 - R) * 0.93;
      if (dot(away, dir) > 0.96 || (packed && abs(out_.z) < 0.5)) clear += pass_ * (packed && abs(out_.z) < 0.5 ? 0.8 : 1.0);
      else {
        vec3 to = qrot(turn, away); float below = lying * saturate(-to.y * 3.0);
        clear += pass_ * below * 0.85;
        if (below < 1.0) L += pass_ * (1.0 - below) * exp(-path * vec3(9.0, 2.0, 5.0)) * seenAlong(w, to, sun);
      }
      T *= R;
      if (T < 0.05) break;
    }
    d = reflect(d, out_.xyz);
  }
  vec3 sky = giIrradiance(uGi, w, qrot(turn, n)) / PI;
  if (uFlashOn > 0.0) sky += giIrradiance(uFlashGi, w, qrot(turn, n)) / PI;
  // Dust on the faces catches the sun. Dice still in their sheet are clean but for the joints, which `diceLight` draws.
  return L + sky * (0.05 + 0.6 * T * vec3(0.75, 0.92, 0.84)) + uSunE * sun * (packed ? 0.005 : 0.03);
}
