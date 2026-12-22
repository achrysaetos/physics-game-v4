// Permanent damage. Marks live in a texture, four texels each:
//   pos.xyz kind | normal.xyz size(radius) | tangent.xyz depth | seed, -, -, -
// The cut a scar made in a face keeps other things in the last five:
//   ... 9 + mean radius of the break | ... | ... corners, or minus the number of radii at even angles | first texel of them, material + 0.99 * powder, depth of the break, raggedness
// Room marks are bucketed in a world grid; a body's marks are one run in the same texture.
uniform sampler2D uMarks;
uniform highp usampler2D uMarkGrid;   // offset << 8 | count
uniform vec4 uMarkGridInfo;           // nx, ny, nz, cells per metre
uniform vec3 uMarkGridMin;
uniform int uMatId;
#ifdef MARK_SHADING
struct Surf {
  vec3 p, n;        // world
  vec3 albedo;
  float rough, metal, ao, coat;
};
#endif

#define MK_BLOOD 6
#define MK_SMEAR 7
#define MK_RUB 8     // size half as wide as what rubbed, depth how thoroughly 0..1, seed: 0 dusty floor, 1 plaster, 2 wood, 4 more where something was only pressed on, then chance
#define MK_SPILL 10
#define MK_CUT 9

struct Mark { vec3 pos, n, t; float size, depth, seed, powder, deep, ragged, broken; int kind; };

vec4 markTexel(int i) { return texelFetch(uMarks, ivec2(i & 1023, i >> 10), 0); }
Mark fetchMark(int i) {
  vec4 a = markTexel(i * 4), b = markTexel(i * 4 + 1), c = markTexel(i * 4 + 2), d = markTexel(i * 4 + 3);
  Mark m; m.pos = a.xyz; m.kind = int(a.w); m.broken = fract(a.w); m.n = b.xyz; m.size = b.w; m.t = c.xyz; m.depth = c.w; m.seed = d.x; m.powder = d.y; m.deep = d.z; m.ragged = d.w;
  return m;
}
uint worldMarkRun(vec3 p) {
  ivec3 n = ivec3(uMarkGridInfo.xyz), c = ivec3(floor((p - uMarkGridMin) * uMarkGridInfo.w));
  if (any(lessThan(c, ivec3(0))) || any(greaterThanEqual(c, n))) return 0u;
  return texelFetch(uMarkGrid, ivec2(c.x + c.z * n.x, c.y), 0).r;
}
uint bodyMarkRun(float code) { int c = int(code); return uint(c & 63) | (uint(c >> 6) << 8u); }
float radiusAt(int base, int i) { return markTexel(base + (i >> 2))[i & 3]; }
/** How far the outline lies from the middle, the way `q` points. */
float rimAt(Mark m, vec2 q) {
  int n = -int(m.depth), base = int(m.seed);
  float a = atan(q.y, q.x) / (2.0 * PI); a = (a < 0.0 ? a + 1.0 : a) * float(n);
  int i = min(int(a), n - 1); float f = a - float(i), r0 = radiusAt(base, i), r1 = radiusAt(base, i + 1 == n ? 0 : i + 1);
  return r0 * r1 / max(mix(r1, r0, f), 1e-6);   // along the straight line between them, like the mesh
}
/** The face crumbles in toward the hole by less than the mesh can show. It never opens a gap: the scar runs on below. */
float crumble(Mark m, vec2 q) {
  if (m.ragged <= 0.0) return 1.2e-4;
  vec3 k = ASKEW * vec3(q, m.size);
  return 1.2e-4 + m.ragged * (0.9 * smoothstep(0.35, 0.8, vnoise(k * 390.0 + 3.0)) + 0.7 * vnoise(k * 1100.0) + 0.5 * vnoise(k * 2900.0 + 7.0));
}
/** True inside the outline the scar was built from. */
bool inCut(Mark m, vec2 q) {
  float r = length(q);
  if (r > m.size) return false;
  float in_ = crumble(m, q);
  if (m.depth < 0.0) return r < rimAt(m, q) - in_;
  q += q * (in_ / max(r, 1e-6));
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
/** True on a face that ran back into the solid from inside the outline, like the side of a tile at a joint. */
bool within(Mark m, vec3 q) { return q.z < 0.012 && q.z > -0.5 * m.deep && inCut(m, q.xy * (1.0 + 0.0009 / max(length(q.xy), 1e-5))); }
/** The faces a cut opens: the one that was hit and whatever lies hidden behind it, down to the bottom of the break. */
bool cutDepth(Mark m, float z) { return z < 0.012 && z > -max(m.deep + 0.002, 0.010); }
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
    if (cutDepth(m, q.z) && (dot(n, m.n) > 0.35 ? inCut(m, q.xy) : within(m, q))) return true;
  }
  return false;
}

#ifdef MARK_SHADING
vec3 fromLocal(Mark m, vec3 v) { return v.x * m.t + v.y * cross(m.n, m.t) + v.z * m.n; }

/** Dust and cloth are never even: fine lines along the way something slid. */
float streaks(vec2 way) { return 0.4 * vnoise(vec3(way.x * 3.0, way.y * 26.0, 11.0)) + 0.35 * vnoise(vec3(way.x * 7.0, way.y * 85.0, 3.0)) + 0.25 * vnoise(vec3(way.x * 24.0, way.y * 310.0, 7.0)); }

/** What the material is as dust. */
vec3 powderOf(int look) {
  switch (look) {
    case MAT_CONCRETE: return vec3(0.42, 0.40, 0.363);
    case MAT_BRICK: return vec3(0.62, 0.38, 0.275);
    case MAT_PLASTER: return vec3(0.84, 0.825, 0.79);
    case MAT_DRYWALL: return vec3(0.86, 0.85, 0.83);
    case MAT_TILE: return vec3(0.80, 0.76, 0.70);
    case LOOK_BASE: return vec3(0.62, 0.58, 0.51);
    case LOOK_ADHESIVE: return vec3(0.50, 0.495, 0.475);
    case LOOK_CEMENT: return vec3(0.53, 0.525, 0.505);
  }
  return vec3(0.6, 0.55, 0.48);
}
/** Dust blown over the face round a crater, thickest at the rim and in streaks, and what of it ran down a wall. */
void powder(Mark m, vec2 q, inout Surf s) {
  float r = length(q), rim = m.depth < 0.0 ? rimAt(m, q) : m.broken, out_ = max(r - rim, 0.0), much = fract(m.powder) / 0.99;
  vec2 e = q / max(r, 1e-5), down = -vec2(m.t.y, cross(m.n, m.t).y); float steep = length(down);
  // Streaks waver, or their sides would be ruled lines.
  vec2 bent = normalize(q + 0.16 * out_ * (vec2(vnoise(vec3(q * 210.0, 1.0)), vnoise(vec3(q * 210.0, 8.0))) - 0.5) * 8.0 + 1e-6);
  float ray = vnoise(vec3(bent * 5.0, m.size * 997.0)), fine = vnoise(ASKEW * vec3(q * 700.0, 2.0)) * 0.55 + vnoise(ASKEW * vec3(q * 2300.0, 5.0)) * 0.45;
  // It goes in jets: some of the rim stays clean.
  float cover = smoothstep(0.12, 0.62, ray) * exp(-out_ / (rim * (0.03 + 0.80 * ray * ray * ray)));
  if (steep > 0.3) {
    down /= steep;
    // Cement goes on running out of its sack, and spreads as it slides.
    float pour = int(m.powder) == LOOK_CEMENT ? 1.0 : 0.0, x = dot(q, vec2(-down.y, down.x)), y = dot(q, down), run = 0.6 * vnoise(vec3(x * 160.0 + 11.0 * vnoise(vec3(q * 60.0, 3.0)), y * 26.0, m.size * 577.0)) + 0.4 * vnoise(vec3(x * 420.0, y * 70.0, 4.0));
    x /= 1.0 + pour * (0.4 + max(y, 0.0) / (2.6 * rim));
    float wide = smoothstep(1.15, 0.0, abs(x) / (rim * (0.7 + 0.6 * run)));
    cover = max(cover, steep * wide * smoothstep(0.0, rim, y) * exp(-out_ / (rim * (0.25 + 0.6 * pour + 1.9 * run * run) * (1.0 + 7.0 * pour))) * (0.72 + 0.8 * pour));
  }
  cover = much * smoothstep(0.0, 0.70, cover - 0.46 * fine);
  if (cover < 0.004) return;
  s.albedo = mix(s.albedo, powderOf(int(m.powder)) * (0.9 + 0.2 * fine), 0.88 * cover);
  s.rough = mix(s.rough, 0.96, cover); s.metal *= 1.0 - cover; s.coat *= 1.0 - cover;
}

/** A little heap of powder: a soft cone with lumps in it, thin and blotchy where it ran out over the floor. */
void spill(Mark m, vec2 q, inout Surf s) {
  if (m.size < 1e-4) return;
  vec3 k = vec3(q, m.seed * 7.0); q.x -= 0.25 * max(q.x, 0.0);
  float r = length(q) / m.size + 0.55 * (vnoise(k * 45.0) - 0.5) + 0.30 * (vnoise(k * 170.0) - 0.5), lump = vnoise(k * 520.0), fine = vnoise(k * 1700.0);
  float cover = max(smoothstep(0.95, 0.60, r), 0.9 * smoothstep(1.5, 0.6, r) * smoothstep(0.35, 0.75, 0.5 * lump + 0.5 * fine));
  s.albedo = mix(s.albedo, powderOf(LOOK_CEMENT) * (0.84 + 0.18 * lump + 0.12 * fine), cover);
  s.rough = mix(s.rough, 0.97, cover); s.metal *= 1.0 - cover; s.coat *= 1.0 - cover;
  vec2 lean = normalize(q + 1e-6) * 2.0 * m.depth / m.size * smoothstep(0.0, 0.25, r) * smoothstep(1.1, 0.6, r) + 0.9 * (vec2(vnoise(k * 300.0), vnoise(k * 300.0 + 9.0)) - 0.5);
  s.n = normalize(s.n + fromLocal(m, vec3(lean, 0.0)) * cover);
}

struct Wet { float film, depth, flat_, inside; vec3 lean; };
/** Applies the marks in a run to a surface. Returns false where the surface is gone. */
bool applyMarks(uint run, inout Surf s, vec3 p) {
  int count = int(run & 255u), first = int(run >> 8u);
  Wet wet = Wet(0.0, 0.0, 0.0, 0.0, vec3(0.0)); vec3 face = vec3(0.0);
  vec2 rub = vec2(0.0); int rubbed = 0; vec3 lie = vec3(0.0), heap = vec3(0.0), face0 = s.n;
  for (int i = 0; i < count; i++) {
    Mark m = fetchMark(first + i);
    vec3 q = markLocal(m, p);
    if (m.kind == MK_CUT) {
      float facing = dot(s.n, m.n);
      if (cutDepth(m, q.z) && (facing < 0.35 ? within(m, q) : inCut(m, q.xy))) return false;
      // A full sack is round: what runs down it follows the bulge.
      bool pours = int(m.powder) == LOOK_CEMENT;
      if (fract(m.powder) > 0.02 && facing > (pours ? 0.1 : 0.35) && abs(q.z) < (pours ? 0.05 : 0.004) && dot(q.xy, q.xy) < sq((pours ? 14.0 : 6.0) * m.size)) powder(m, q.xy, s);
      continue;
    }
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
    if (m.kind == MK_SPILL) { spill(m, q.xy, s); continue; }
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
