// A moment of the blood round one wound: cloth drinks it and passes it on, what cloth will not hold runs downhill, and all of it dries.
in vec2 vUv;
out vec4 o;                  // share of what the weave can hold, mm that lie on top, dryness, 1
uniform sampler2D uState, uMap, uBones;
uniform int uPerson, uWhich;
uniform ivec2 uOrigin;
uniform float uStep, uInflow; // s, mL
const float H = 2.0 * PATCH_HALF / float(PATCH_TEXELS);
const float HOLDS = 0.4;     // mm of blood in the weave: jersey takes up about twice its weight
const float STAYS = 0.14;    // share below which it no longer creeps on
const float CREEP = 1.2e-4;  // m2/s when soaked
ivec2 tile(ivec2 c) { return uOrigin + clamp(c, ivec2(0), ivec2(PATCH_TEXELS - 1)); }
void main() {
  ivec2 c = ivec2(vUv * float(PATCH_TEXELS));
  vec4 m = texelFetch(uMap, tile(c), 0);
  if (m.a < 0.5) { o = vec4(0.0); return; }
  Wound w = woundAt(uPerson, uWhich);
  vec4 s = texelFetch(uState, tile(c), 0);
  bool cloth = m.y < 1.5;
  vec2 at = (vec2(c) + 0.5) * H - PATCH_HALF;
  float soak = s.r, film = s.g;

  // Downhill in the pose of the moment.
  vec4 q = texelFetch(uBones, ivec2(int(m.x + 0.5) * 2, uPerson), 0);
  vec3 down = qrot(vec4(-q.xyz, q.w), vec3(0.0, -1.0, 0.0)), side = cross(w.up, w.out_);
  float turn = w.limb > 0.0 ? at.x / (w.limb * w.stretch) : 0.0;
  vec2 fall = vec2(dot(down, side * cos(turn) - w.out_ * sin(turn)), dot(down, w.up));
  vec3 place = vec3(at, w.seed * 7.0);
  float wander = (vnoise(place * 55.0) - 0.5) * 1.5;
  fall = mat2(cos(wander), sin(wander), -sin(wander), cos(wander)) * fall;

  // Folds and seams a few centimetres apart let it through or hold it up.
  float lobes = vnoise(place * vec3(31.0, 24.0, 1.0) + 11.0), uneven = (0.2 + 2.8 * lobes * lobes) * (0.5 + 1.0 * vnoise(place * 130.0)), grain = vnoise(place * vec3(210.0, 90.0, 1.0) + 5.0);
  float hold = cloth ? 0.30 + 0.45 * grain : 0.05 + 0.16 * grain;
  float mine = max(soak - STAYS, 0.0) / (1.0 - STAYS);
  float creep = 0.0, sink = 0.0, run = 0.0, level = 0.0;
  const ivec2 TO[4] = ivec2[4](ivec2(1, 0), ivec2(-1, 0), ivec2(0, 1), ivec2(0, -1));
  for (int k = 0; k < 4; k++) {
    ivec2 n = c + TO[k];
    if (any(lessThan(n, ivec2(0))) || any(greaterThanEqual(n, ivec2(PATCH_TEXELS)))) continue;
    vec4 nm = texelFetch(uMap, tile(n), 0);
    if (nm.a < 0.5) continue;
    vec4 ns = texelFetch(uState, tile(n), 0);
    float along = dot(vec2(TO[k]), fall);
    bool both = cloth && nm.y < 1.5;
    if (both) {
      float theirs = max(ns.r - STAYS, 0.0) / (1.0 - STAYS);
      float knit = k < 2 ? 0.9 : 1.1;
      // The last of it wicks on thinly past the wet front.
      creep += min(CREEP * knit * uneven * (0.5 * (mine + theirs) + 0.10) * uStep / (H * H), 0.15) * (ns.r - soak);
      float drip = 0.006 * uStep / H;
      sink += min(drip * max(-along, 0.0), 0.2) * theirs * theirs * (1.0 - soak) - min(drip * max(along, 0.0), 0.2) * mine * mine * (1.0 - ns.r);
    }
    // A film of 0.3 mm of blood runs 8 cm in a second down a wall.
    float a = max(film - hold, 0.0), b = max(ns.g - hold, 0.0), speed = (both ? 0.25 : 0.87) * uStep / H;
    run += b * min(speed * ns.g * ns.g * max(-along, 0.0), 0.24) - a * min(speed * film * film * max(along, 0.0), 0.24);
    level += 0.14 * smoothstep(0.02, both ? 0.12 : 0.35, max(film, ns.g)) * (ns.g - film);
  }
  soak += creep + sink; film = max(film + run + level, 0.0);

  float r = length(at);
  if (w.kind < 2) film += uInflow * 1e3 / (PI * 16.0) * exp(-sq(r / 0.004));
  else film += uInflow * 1e3 / (PI * 900.0) * exp(-sq(r / 0.034)) * 2.4 * smoothstep(0.38, 0.62, 0.6 * vnoise(place * 90.0) + 0.4 * vnoise(place * 260.0));
  if (cloth) {
    float take = min(film, max(1.0 - soak, 0.0) * HOLDS) * (1.0 - exp(-uStep / 0.02));
    soak += take / HOLDS; film -= take;
  }
  bool fresh = soak > s.r + 0.004 || film > s.g + 0.004;
  float dry = s.b + uStep / (cloth ? 70.0 + 200.0 * saturate(film) : 40.0 + 500.0 * film) * (1.0 - s.b);
  if (fresh) dry *= exp(-uStep / 0.4);
  o = vec4(clamp(soak, 0.0, 1.0), min(film, 4.0), soak + film > 0.004 ? dry : 0.0, 1.0);
}
