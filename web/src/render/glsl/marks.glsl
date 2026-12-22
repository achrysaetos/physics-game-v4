// Permanent damage. Marks live in a texture, four texels each:
//   pos.xyz kind | normal.xyz size(radius) | tangent.xyz depth | seed, -, -, -
// Room marks are bucketed in a world grid; a body's marks are one run in the same texture.
uniform sampler2D uMarks;
uniform highp usampler2D uMarkGrid;   // offset << 8 | count
uniform vec4 uMarkGridInfo;           // nx, ny, nz, cells per metre
uniform vec3 uMarkGridMin;
#ifndef MARK_SHADING
uniform int uMatId;
#endif

#define MK_BLOOD 6
#define MK_SMEAR 7
#define MK_RUB 8     // size half as wide as what rubbed, depth how thoroughly 0..1, seed: 0 dusty floor, 1 plaster, 2 wood, 4 more where something was only pressed on, then chance
#define MK_CUT 9

struct Mark { vec3 pos, n, t; float size, depth, seed; int kind; };

vec4 markTexel(int i) { return texelFetch(uMarks, ivec2(i & 1023, i >> 10), 0); }
Mark fetchMark(int i) {
  vec4 a = markTexel(i * 4), b = markTexel(i * 4 + 1), c = markTexel(i * 4 + 2), d = markTexel(i * 4 + 3);
  Mark m; m.pos = a.xyz; m.kind = int(a.w); m.n = b.xyz; m.size = b.w; m.t = c.xyz; m.depth = c.w; m.seed = d.x;
  return m;
}
uint worldMarkRun(vec3 p) {
  ivec3 n = ivec3(uMarkGridInfo.xyz), c = ivec3(floor((p - uMarkGridMin) * uMarkGridInfo.w));
  if (any(lessThan(c, ivec3(0))) || any(greaterThanEqual(c, n))) return 0u;
  return texelFetch(uMarkGrid, ivec2(c.x + c.z * n.x, c.y), 0).r;
}
uint bodyMarkRun(float code) { int c = int(code); return uint(c & 63) | (uint(c >> 6) << 8u); }
/** Even-odd test against the outline the scar was built from, so the edge meets its mesh exactly. */
bool inCut(Mark m, vec2 q) {
  float r = length(q);
  if (r > m.size) return false;
  q += q * (1.2e-4 / max(r, 1e-6));   // the face keeps a hair over the scar's rim, so no light leaks along the seam
  int n = int(m.depth), base = int(m.seed); bool inside = false;
  vec4 t = markTexel(base + (n - 1) / 2); vec2 a = ((n - 1) & 1) == 1 ? t.zw : t.xy;
  for (int i = 0; i < n; i++) {
    if ((i & 1) == 0) t = markTexel(base + i / 2);
    vec2 b = (i & 1) == 1 ? t.zw : t.xy;
    if ((a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x) inside = !inside;
    a = b;
  }
  return inside;
}
vec3 markLocal(Mark m, vec3 p) {
  vec3 d = p - m.pos;
  return vec3(dot(d, m.t), dot(d, cross(m.n, m.t)), dot(d, m.n));
}
/** True where a piece of the face is gone: used by every pass that decides what blocks light. */
bool inHole(uint run, vec3 p, vec3 n) {
  int count = int(run & 255u), first = int(run >> 8u);
  for (int i = 0; i < count; i++) {
    Mark m = fetchMark(first + i);
    if (m.kind != MK_CUT) continue;
    vec3 q = markLocal(m, p);
    if (abs(q.z) < 0.010 && dot(n, m.n) > 0.5 && inCut(m, q.xy)) return true;
  }
  return false;
}

#ifdef MARK_SHADING
vec3 fromLocal(Mark m, vec3 v) { return v.x * m.t + v.y * cross(m.n, m.t) + v.z * m.n; }

/** Dust and cloth are never even: fine lines along the way something slid. */
float streaks(vec2 way) { return 0.4 * vnoise(vec3(way.x * 3.0, way.y * 26.0, 11.0)) + 0.35 * vnoise(vec3(way.x * 7.0, way.y * 85.0, 3.0)) + 0.25 * vnoise(vec3(way.x * 24.0, way.y * 310.0, 7.0)); }

struct Wet { float film, depth, flat_, inside; vec3 lean; };
/** Applies the marks in a run to a surface. Returns false where the surface is gone. */
bool applyMarks(uint run, inout Surf s, vec3 p) {
  int count = int(run & 255u), first = int(run >> 8u);
  Wet wet = Wet(0.0, 0.0, 0.0, 0.0, vec3(0.0)); vec3 face = vec3(0.0);
  vec2 rub = vec2(0.0); int rubbed = 0; vec3 lie = vec3(0.0), heap = vec3(0.0), face0 = s.n;
  for (int i = 0; i < count; i++) {
    Mark m = fetchMark(first + i);
    vec3 q = markLocal(m, p);
    if (m.kind == MK_CUT) { if (abs(q.z) < 0.010 && dot(s.n, m.n) > 0.35 && inCut(m, q.xy)) return false; continue; }
    if (m.kind == MK_RUB) {
      float r = length(q.xy);
      if (r > m.size * 1.9 || abs(q.z) > 0.012 || dot(s.n, m.n) < 0.25) continue;
      // Streaks run on from one mark to the next, because they are laid out in the room and not in the mark.
      vec3 side = cross(m.n, m.t);
      vec2 way = vec2(dot(p, m.t), dot(p, side));
      bool pressed = int(m.seed) >= 4;
      float chance = fract(m.seed), streak = pressed ? fbm(vec3(way * 38.0, chance * 9.0)) : streaks(way);
      float rim = 1.0 - length(q.xy / vec2(m.size * 1.35, m.size)) + 0.5 * (fbm(vec3(way / m.size * 1.3, chance * 5.0)) - 0.5) + 0.22 * (streak - 0.5);
      // A light touch takes a little off everywhere; it does not draw a few black lines.
      float full = smoothstep(0.0, 0.45, rim) * mix(0.35, 1.0, m.depth) * (0.4 * m.depth + (1.0 - 0.4 * m.depth) * smoothstep(0.45 - 0.45 * m.depth, 1.05 - 0.3 * m.depth, streak));
      float ridge = pressed ? 0.0 : smoothstep(-0.2, -0.05, rim) * (1.0 - smoothstep(-0.05, 0.12, rim)) * m.depth;
      if (full > rub.x) {
        rub.x = full;
        // What is left of the dust stands up between the streaks and catches light that skims the face.
        lie = pressed ? vec3(0.0) : side * (0.0016 * (streak - streaks(way + vec2(0.0, 0.002))) / 0.002);
      }
      if (ridge > rub.y) { rub.y = ridge; heap = fromLocal(m, vec3(q.xy / max(r, 1e-6), 0.0)) * 0.9 * smoothstep(0.0, 0.10, abs(rim + 0.05)) * (rim > -0.05 ? -0.22 : 0.22); }
      rubbed = int(m.seed) & 3; face0 = m.n;
      continue;
    }
    bool smear = m.kind == MK_SMEAR;
    float reach = m.size * (smear ? 4.0 : 1.6) + 0.002, r = length(q.xy);
    if (r > reach || abs(q.z) > 0.012 || dot(s.n, m.n) < 0.25) continue;
    vec2 e = smear ? q.xy / vec2(m.size * 3.0, m.size) : q.xy / m.size;
    float streak = smear ? vnoise(vec3(q.x * 25.0, q.y * 420.0, m.seed * 13.0)) : 0.5;
    float edge = length(e) + 0.34 * (fbm(vec3(q.xy / m.size * 1.6, m.seed * 19.0)) - 0.5) + 0.7 * (smear ? 0.5 - streak : 0.0);
    if (!smear) edge += 0.0022 / m.size * (fbm(vec3(q.xy * 160.0, 3.0)) - 0.5);
    float inside = (1.0 - edge) * m.size;           // metres from the rim
    if (inside <= 0.0) continue;
    float film = smear ? smoothstep(0.0, 0.06, 1.0 - edge) * saturate(m.depth * 6000.0) * (0.45 + 0.55 * streak) : smoothstep(0.0, 0.0006, inside);
    wet.film = max(wet.film, film * 0.97); wet.depth = max(wet.depth, m.depth * (smear ? 1.0 : smoothstep(0.0, min(0.004, 0.9 * m.size), inside) * mix(0.25, 1.0, smoothstep(0.004, 0.02, m.size))));
    face = m.n;
    if (!smear) { wet.flat_ = max(wet.flat_, film); if (inside > wet.inside) { wet.inside = inside; wet.lean = fromLocal(m, vec3(q.xy / max(r, 1e-6), 0.0)) * smoothstep(0.003, 0.02, m.size); } }
  }
  if (rub.x + rub.y > 0.0) {
    if (rubbed == 0) {
      s.albedo *= mix(vec3(1.0), vec3(0.50, 0.48, 0.455), rub.x);
      s.albedo = mix(s.albedo, s.albedo * 1.12 + 0.03, rub.y * (1.0 - rub.x));
      s.rough = mix(s.rough, s.rough * 0.85, rub.x);
      s.n = normalize(mix(s.n, normalize(mix(s.n, face0, 0.5)), rub.x) + lie * rub.x + heap * rub.y * (1.0 - rub.x));
    } else if (rubbed == 1) {
      // Cloth polishes plaster and leaves some of its dirt.
      s.albedo *= mix(vec3(1.0), vec3(0.72, 0.70, 0.675), rub.x);
      s.rough = mix(s.rough, s.rough * 0.7, rub.x);
      s.n = normalize(mix(s.n, face0, 0.4 * rub.x) + 0.4 * lie * rub.x);
    } else {
      s.albedo *= mix(vec3(1.0), vec3(0.86, 0.85, 0.83), rub.x);
      s.rough = mix(s.rough, s.rough * 0.9, rub.x);
    }
  }
  if (wet.film > 0.0) {
    // Pools that touch are one pool: a level mirror with a rounded rim, clear red where it is thin and nearly black where it is deep.
    s.albedo = mix(s.albedo, under(s.albedo, max(wet.depth, 6e-5), 0.0), wet.film);
    s.rough = mix(s.rough, mix(0.32, 0.07, wet.flat_), wet.film); s.metal *= 1.0 - wet.film;
    s.n = normalize(mix(s.n, normalize(face), max(wet.flat_, 0.4 * wet.film)) + wet.lean * 0.75 * (1.0 - smoothstep(0.0, 0.0028, wet.inside)) * wet.flat_);
    s.ao = mix(s.ao, 1.0, wet.flat_);
  }
  return true;
}
#endif
