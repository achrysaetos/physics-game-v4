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

#define MK_HOLE 0
#define MK_EXIT 1
#define MK_CRATER 2
#define MK_DENT 3
#define MK_CHIP 4
#define MK_SCUFF 5
#define MK_BLOOD 6
#define MK_SMEAR 7
#define MK_SPLINTER 8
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
// Ragged closed outline: radius multiplier around 1 for a direction.
float ragged(vec2 dir, float seed, float freq, float amp) {
  return 1.0 + amp * (2.0 * vnoise(vec3(dir * freq, seed * 91.7)) - 1.0)
             + 0.5 * amp * (2.0 * vnoise(vec3(dir * freq * 2.7, seed * 37.3 + 9.0)) - 1.0);
}
float holeRadius(Mark m, vec2 dir) {
  if (uMatId == MAT_PINE || uMatId == MAT_PLY || m.kind == MK_SPLINTER) {
    vec2 e = dir * vec2(0.55, 1.15);
    return m.size / length(e) * ragged(dir, m.seed, 2.5, 0.35) * 0.8;
  }
  return m.size * (m.kind == MK_EXIT ? ragged(dir, m.seed, 1.9, 0.32) : ragged(dir, m.seed, 2.2, 0.12));
}
bool isHole(Mark m) { return m.kind == MK_HOLE || m.kind == MK_EXIT; }

/** True where a hole goes right through: used by every pass that decides what blocks light. */
bool inHole(uint run, vec3 p, vec3 n) {
  int count = int(run & 255u), first = int(run >> 8u);
  for (int i = 0; i < count; i++) {
    Mark m = fetchMark(first + i);
    vec3 q = markLocal(m, p);
    if (m.kind == MK_CUT) { if (abs(q.z) < 0.010 && dot(n, m.n) > 0.5 && inCut(m, q.xy)) return true; continue; }
    if (!isHole(m)) continue;
    if (abs(q.z) > 0.012 || abs(dot(n, m.n)) < 0.3) continue;
    float r = length(q.xy);
    if (r < m.size * 1.9 && r < holeRadius(m, q.xy / max(r, 1e-6))) return true;
  }
  return false;
}

#ifdef MARK_SHADING
vec3 innerAlbedo(vec3 q, float seed) { return brokenAlbedo(q + seed * 0.07); }
float craterHeight(Mark m, vec2 q) {
  float r = length(q); vec2 dir = q / max(r, 1e-6);
  float R = m.size * ragged(dir, m.seed, 1.7, 0.28), x = r / R;
  if (x >= 1.0) return 0.0;
  float bowl = 1.0 - smoothstep(0.0, 1.0, x);
  float facets = vnoise(vec3(q / m.size * 3.1, m.seed * 53.0)) * 0.45 + vnoise(vec3(q / m.size * 8.0, m.seed * 23.0)) * 0.22;
  return -m.depth * bowl * (0.62 + facets);
}
float dentHeight(Mark m, vec2 q) {
  float x = length(q) / m.size;
  return m.depth * (-exp(-x * x * 2.6) + 0.22 * exp(-sq((x - 1.25) * 3.2)));
}
vec3 fromLocal(Mark m, vec3 v) { return v.x * m.t + v.y * cross(m.n, m.t) + v.z * m.n; }

/** Applies the marks in a run to a surface. Returns false where the surface is gone. */
bool applyMarks(uint run, inout Surf s, vec3 p, vec3 view) {
  int count = int(run & 255u), first = int(run >> 8u);
  for (int i = 0; i < count; i++) {
    Mark m = fetchMark(first + i);
    vec3 q = markLocal(m, p);
    if (m.kind == MK_CUT) { if (abs(q.z) < 0.010 && dot(s.n, m.n) > 0.35 && inCut(m, q.xy)) return false; continue; }
    float reach = m.size * (isHole(m) ? 4.5 : (m.kind == MK_SMEAR || m.kind == MK_SCUFF || m.kind == MK_SPLINTER) ? 4.0 : 1.6) + 0.002;
    float r = length(q.xy);
    if (r > reach || abs(q.z) > max(0.012, m.depth) || dot(s.n, m.n) < 0.25) continue;
    vec2 dir = q.xy / max(r, 1e-6);
    vec3 v = vec3(dot(view, m.t), dot(view, cross(m.n, m.t)), dot(view, m.n)); // toward the eye

    if (isHole(m)) {
      float R = holeRadius(m, dir), x = r / R;
      if (x < 1.0) {
        vec2 dxy = -v.xy / max(v.z, 0.05);       // sideways travel per metre of depth
        float a = dot(dxy, dxy), b = dot(q.xy, dxy), c = r * r - R * R;
        float t = a > 1e-6 ? (-b + sqrt(max(b * b - a * c, 0.0))) / a : 1e9;
        if (t > max(m.depth, 0.001)) return false;
        vec2 hit = q.xy + dxy * t;
        s.albedo = innerAlbedo(vec3(hit, -t), m.seed);
        s.n = normalize(fromLocal(m, vec3(-normalize(hit), 0.35)));
        s.rough = 0.95; s.metal = 0.0; s.coat = 0.0;
        s.ao *= mix(0.85, 0.35, saturate(t / max(m.depth, 0.001)));
        continue;
      }
      bool wood = uMatId == MAT_PINE || uMatId == MAT_PLY;
      float tornR = (m.kind == MK_EXIT ? 2.1 : 1.45) * ragged(dir, m.seed + 0.37, 2.7, wood ? 0.25 : 0.38);
      vec2 qe = wood ? q.xy * vec2(0.4, 1.3) : q.xy;
      float y = length(qe) / m.size;
      if (y < tornR) {
        float e = saturate((tornR - y) / 0.25);
        float g = vnoise(vec3(q.xy * 1800.0, m.seed * 11.0));
        s.albedo = mix(s.albedo, innerAlbedo(vec3(q.xy, 0.0), m.seed), e);
        s.rough = mix(s.rough, 0.95, e); s.metal *= 1.0 - e; s.coat *= 1.0 - e;
        float lift = (m.kind == MK_EXIT ? 0.9 : -0.35) * (1.0 - e * 0.5);
        s.n = normalize(s.n + fromLocal(m, vec3(-dir * lift + (g - 0.5) * 0.35, 0.0)));
        // Shadowed lip of the torn paper.
        s.ao *= 1.0 - 0.45 * smoothstep(0.0, 0.5, e) * smoothstep(1.0, 0.5, e);
      } else if (m.kind == MK_HOLE) {
        float soot = exp(-sq((y - tornR) * 3.0)) * 0.45;
        s.albedo *= 1.0 - soot;
      }
      // Fine powder blown over the face around the hole.
      float powder = 0.5 * exp(-sq(y / 2.6)) * smoothstep(0.3, 0.8, fbm(vec3(q.xy * 260.0, m.seed * 5.0)));
      if (!wood && uMatId <= MAT_DRYWALL) s.albedo = mix(s.albedo, innerAlbedo(vec3(q.xy, 0.0), m.seed), powder);
    } else if (m.kind == MK_CRATER || m.kind == MK_CHIP) {
      vec2 at = q.xy, step2 = -v.xy / max(v.z, 0.12) * (m.depth / 10.0);
      float z = 0.0;
      for (int k = 0; k < 10; k++) { if (craterHeight(m, at) >= z) break; at += step2; z -= m.depth / 10.0; }
      float h = craterHeight(m, at);
      if (h < 0.0) {
        float e = m.size * 0.035;
        vec2 g = vec2(craterHeight(m, at + vec2(e, 0)) - h, craterHeight(m, at + vec2(0, e)) - h) / e;
        float k = smoothstep(0.0, -0.12 * m.depth, h);
        s.albedo = mix(s.albedo, innerAlbedo(vec3(at, h), m.seed), k);
        s.n = normalize(mix(s.n, normalize(fromLocal(m, vec3(-g, 1.0))), k));
        s.rough = mix(s.rough, 0.96, k); s.metal *= 1.0 - k; s.coat *= 1.0 - k;
        s.ao *= mix(1.0, 0.5, saturate(-h / m.depth) * k);
      } else {
        float halo = exp(-sq(r / (m.size * 1.25))) * 0.35;
        s.albedo = mix(s.albedo, innerAlbedo(q, m.seed), halo * vnoise(vec3(q.xy * 500.0, m.seed)));
        s.rough = mix(s.rough, 0.95, halo); s.coat *= 1.0 - halo;
      }
    } else if (m.kind == MK_DENT) {
      float e = m.size * 0.04, h = dentHeight(m, q.xy);
      vec2 g = vec2(dentHeight(m, q.xy + vec2(e, 0)) - h, dentHeight(m, q.xy + vec2(0, e)) - h) / e;
      s.n = normalize(s.n + fromLocal(m, vec3(-g, 0.0)));
      float bare = 1.0 - smoothstep(0.55, 0.62, r / m.size * ragged(dir, m.seed, 3.0, 0.3));
      if (uMatId == MAT_STEEL || uMatId == MAT_ALU) {
        s.albedo = mix(s.albedo, innerAlbedo(q, m.seed) * (0.75 + 0.3 * vnoise(vec3(q.xy * 2200.0, 1.0))), bare);
        s.metal = mix(s.metal, 1.0, bare); s.rough = mix(s.rough, 0.38, bare); s.coat *= 1.0 - bare;
      }
    } else if (m.kind == MK_SCUFF) {
      vec2 e = q.xy / vec2(m.size * 3.0, m.size * 0.6);
      float k = smoothstep(1.0, 0.2, length(e)) * smoothstep(0.35, 0.7, vnoise(vec3(q.x * 60.0, q.y * 900.0, m.seed * 77.0)));
      s.albedo = mix(s.albedo, innerAlbedo(q, m.seed), 0.5 * k); s.rough = mix(s.rough, 0.7, k * 0.6); s.coat *= 1.0 - 0.6 * k;
    } else if (m.kind == MK_SPLINTER) {
      vec2 e = q.xy / vec2(m.size * 3.2, m.size * 0.75);
      float fibre = vnoise(vec3(q.x * 40.0, q.y * 1100.0, m.seed * 31.0));
      float k = smoothstep(1.0, 0.75, length(e) + 0.45 * (fibre - 0.5));
      s.albedo = mix(s.albedo, innerAlbedo(vec3(q.x * 0.05, q.y, 0.0), m.seed), k);
      s.n = normalize(s.n + k * fromLocal(m, vec3(0.0, (fibre - 0.5) * 1.6, 0.0)));
      s.rough = mix(s.rough, 0.9, k); s.coat *= 1.0 - k; s.ao *= 1.0 - 0.3 * k * fibre;
    } else {
      bool smear = m.kind == MK_SMEAR;
      vec2 e = smear ? q.xy / vec2(m.size * 3.0, m.size) : q.xy / m.size;
      float streak = smear ? vnoise(vec3(q.x * 25.0, q.y * 420.0, m.seed * 13.0)) : 0.5;
      float edge = length(e) + 0.30 * (fbm(vec3(q.xy / m.size * 1.6, m.seed * 19.0)) - 0.5) + 0.7 * (smear ? 0.5 - streak : 0.0);
      float k = smoothstep(1.0, 0.94, edge);
      float film = k * saturate(m.depth * 6000.0) * (smear ? 0.45 + 0.55 * streak : 1.0);
      s.albedo = mix(s.albedo, mix(vec3(0.19, 0.012, 0.008), vec3(0.075, 0.004, 0.003), saturate(m.depth * 1200.0)), film * 0.96);
      s.rough = mix(s.rough, smear ? 0.32 : 0.09, film); s.metal *= 1.0 - film;
      s.n = normalize(mix(s.n, m.n, film * 0.85));
      float rim = k * smoothstep(0.80, 0.94, edge);
      if (!smear) s.n = normalize(s.n + fromLocal(m, vec3(dir * rim * 0.5, 0.0)));
    }
  }
  return true;
}
#endif
