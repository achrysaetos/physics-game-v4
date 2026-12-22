// What broken material looks like inside. Layers are the failure crate's `Layer`; q is in the scar's or
// piece's own frame, metres, x along the grain.
#define LAYER_FACE 0
#define LAYER_BROKEN 1
#define LAYER_CRUSHED 2
#define LAYER_PAPER 3
#define LAYER_BARE 4
#define LAYER_COPPER 5
#define LAYER_LEAD 6
#define LAYER_WOOD 7
#define LAYER_GLASS 8
#define LAYER_THREAD 9
#define LAYER_BEHIND 10
#define LAYER_CRACK 11

/** What a scar is made of inside, see `Core` in frame.ts. A loose piece has none. */
struct Core { bool known; float seed, radius, pit, lead; vec4 looks, to; };
Core fetchCore(float code) {
  int i = int(code) - 1;
  if (i < 0) return Core(false, 0.0, 1.0, 0.0, 0.0, vec4(uMatId), vec4(9.0));
  vec4 a = markTexel(i);
  return Core(true, a.x, a.y, a.z, a.w, markTexel(i + 2), markTexel(i + 3));
}
int lookAt(Core c, float deep) { return int(deep < c.to.x ? c.looks.x : deep < c.to.y ? c.looks.y : deep < c.to.z ? c.looks.z : c.looks.w); }

/** Value noise and its slope. */
vec4 noised(vec3 p) {
  vec3 i = floor(p), f = p - i, u = f * f * (3.0 - 2.0 * f), du = 6.0 * f * (1.0 - f);
  float a = hash13(i), b = hash13(i + vec3(1, 0, 0)), c = hash13(i + vec3(0, 1, 0)), d = hash13(i + vec3(1, 1, 0));
  float e = hash13(i + vec3(0, 0, 1)), g = hash13(i + vec3(1, 0, 1)), h = hash13(i + vec3(0, 1, 1)), j = hash13(i + vec3(1, 1, 1));
  float k1 = b - a, k2 = c - a, k3 = e - a, k4 = a - b - c + d, k5 = a - c - e + h, k6 = a - b - e + g, k7 = -a + b + c - d + e - g - h + j;
  return vec4(a + k1 * u.x + k2 * u.y + k3 * u.z + k4 * u.x * u.y + k5 * u.y * u.z + k6 * u.z * u.x + k7 * u.x * u.y * u.z,
    du * (vec3(k1, k2, k3) + u.yzx * vec3(k4, k5, k6) + u.zxy * vec3(k6, k4, k5) + k7 * u.yzx * u.zxy));
}

/** Broken body: colour in its hollows and on its heights, how coarse and how steep it broke, the grains set in it. */
struct Body { vec3 low, high; float coarse, steep; float cell, share; vec3 dark, pale; float rough; };
Body bodyOf(int look) {
  switch (look) {
    case MAT_CONCRETE: return Body(vec3(0.36, 0.345, 0.32), vec3(0.56, 0.545, 0.51), 260.0, 0.62, 0.0115, 0.62, vec3(0.20, 0.195, 0.19), vec3(0.56, 0.49, 0.39), 0.95);
    case MAT_BRICK: return Body(vec3(0.40, 0.135, 0.07), vec3(0.62, 0.275, 0.155), 330.0, 0.66, 0.0062, 0.42, vec3(0.20, 0.085, 0.06), vec3(0.72, 0.55, 0.40), 0.95);
    case MAT_PLASTER: return Body(vec3(0.70, 0.685, 0.65), vec3(0.83, 0.815, 0.78), 420.0, 0.34, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.95);
    case LOOK_BASE: return Body(vec3(0.42, 0.385, 0.32), vec3(0.62, 0.575, 0.495), 430.0, 0.52, 0.0027, 0.60, vec3(0.30, 0.245, 0.18), vec3(0.76, 0.70, 0.60), 0.95);
    case LOOK_ADHESIVE: return Body(vec3(0.37, 0.365, 0.345), vec3(0.52, 0.515, 0.49), 520.0, 0.36, 0.0021, 0.45, vec3(0.28, 0.27, 0.25), vec3(0.64, 0.62, 0.57), 0.95);
    case MAT_DRYWALL: return Body(vec3(0.72, 0.71, 0.685), vec3(0.83, 0.82, 0.80), 520.0, 0.34, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.95);
    case MAT_PINE: return Body(vec3(0.56, 0.37, 0.19), vec3(0.76, 0.58, 0.36), 700.0, 0.40, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.9);
    case MAT_PLY: return Body(vec3(0.48, 0.32, 0.18), vec3(0.68, 0.50, 0.32), 700.0, 0.40, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.9);
    case MAT_TILE: return Body(vec3(0.66, 0.56, 0.45), vec3(0.79, 0.70, 0.59), 620.0, 0.22, 0.0019, 0.22, vec3(0.50, 0.38, 0.28), vec3(0.86, 0.80, 0.71), 0.9);
    case MAT_POLYMER: return Body(vec3(0.085), vec3(0.12, 0.12, 0.125), 500.0, 0.25, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.6);
    case MAT_RUBBER: case MAT_SOLE: return Body(vec3(0.030), vec3(0.055, 0.055, 0.058), 700.0, 0.4, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.95);
    case MAT_CARD: return Body(vec3(0.42, 0.31, 0.19), vec3(0.60, 0.46, 0.30), 900.0, 0.4, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.95);
    case MAT_SKIN: return Body(vec3(0.20, 0.028, 0.024), vec3(0.28, 0.042, 0.036), 500.0, 0.4, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.5);
    case MAT_WOOL: return Body(vec3(0.45, 0.36, 0.17), vec3(0.72, 0.61, 0.34), 900.0, 0.6, 0.0, 0.0, vec3(0.0), vec3(0.0), 1.0);
    case MAT_KEVLAR: return Body(vec3(0.42, 0.34, 0.12), vec3(0.62, 0.52, 0.20), 900.0, 0.4, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.8);
    case MAT_SHELL: return Body(vec3(0.56, 0.54, 0.50), vec3(0.68, 0.66, 0.62), 500.0, 0.25, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.6);
  }
  return Body(vec3(0.42), vec3(0.58), 400.0, 0.4, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.95);
}

/** The grain that shows at `k`, in cells: how deep inside it, how its face leans, and what sort it is. */
struct Grit { float inside; vec3 lean; float sort; };
Grit gritAt(vec3 k, float share) {
  Grit g = Grit(0.0, vec3(0.0), 0.0); vec3 b = floor(k - 0.5);
  for (int i = 0; i < 8; i++) {
    vec3 c = b + vec3(i & 1, (i >> 1) & 1, i >> 2), h = hash33(c);
    if (h.z > share) continue;
    float sort = h.z / share, size = mix(0.24, 0.56, fract(sort * 7.31)); vec3 d = (k - c - 0.5 - (vec3(h.xy, fract(h.x * 13.7)) - 0.5) * 0.7) / size;
    d *= vec3(1.0, 1.0 + 0.5 * h.x, 1.0 + 0.5 * h.y);
    float in_ = 1.0 - max(dot(d, d), 1.15 * max(abs(d.x + 0.4 * d.y), abs(d.z - 0.3 * d.x)));   // rounded with a few flat sides
    if (in_ > g.inside) g = Grit(in_, d, sort);
  }
  return g;
}

/**
 * A broken face. `deep` is metres below the struck face, `up` is the world's up and `n` the face's normal, both in the
 * frame of `q`. Returns how the normal leans.
 */
vec3 broken(inout Surf s, Core c, int look, vec3 q, float deep, vec3 n, vec3 up) {
  Body b = bodyOf(look);
  float px = max(length(dFdx(q)), length(dFdy(q)));
  vec3 k = q + c.seed * vec3(0.00137, 0.00071, 0.00193), lean = vec3(0.0);
  vec4 a = noised(k * b.coarse), m = vec4(0.5, vec3(0.0)), f = m;
  float seeM = smoothstep(0.9, 0.35, px * b.coarse * 3.1), seeF = smoothstep(0.9, 0.35, px * b.coarse * 8.7);
  if (seeM > 0.0) m = mix(m, noised(k * b.coarse * 3.1 + 5.0), seeM);
  if (seeF > 0.0) f = mix(f, noised(k * b.coarse * 8.7 + 9.0), seeF);
  lean = -b.steep * (a.yzw + 0.85 * m.yzw + 0.7 * f.yzw);
  float high = 0.46 * a.x + 0.32 * m.x + 0.22 * f.x;
  vec3 colour = mix(b.low, b.high, smoothstep(0.28, 0.72, high)) * mix(0.90, 1.08, noised(k * 75.0).x);
  s.rough = b.rough;
  float hollow = smoothstep(0.52, 0.24, high);
  if (b.cell > 0.0) {
    Grit g = gritAt(k / b.cell, b.share);
    if (g.inside > 0.0) {
      vec3 stone = mix(b.dark, b.pale, fract(g.sort * 3.7)) * (0.86 + 0.28 * m.x);
      float edge = smoothstep(0.0, 0.16, g.inside);
      // A dark seam where the grain sits in its bed, then its own smoother face.
      colour = mix(colour * 0.62, stone, edge); hollow = mix(max(hollow, 0.7), 0.15 * hollow, edge);
      lean = mix(lean, 0.35 * lean + 0.75 * g.lean * (1.0 - g.inside), edge); s.rough = mix(s.rough, 0.72, edge);
    }
  }
  if (c.known && look != MAT_POLYMER && look != MAT_RUBBER && look != MAT_SKIN) {
    float r = length(q.xy), blot = noised(vec3(normalize(q.xy + 1e-6) * 2.6, c.seed + r * 90.0)).x;
    // The nose crushed what lay under it to flour, and flour settles on whatever faces up.
    float crushed = smoothstep(2.6, 0.7, r / c.pit + 1.6 * (blot - 0.5) + 0.8 * (high - 0.5)), lies = smoothstep(0.35, 0.95, dot(n, up)) * smoothstep(0.75, 0.35, high);
    float flour = max(0.80 * crushed, 0.65 * lies);
    colour = mix(colour, powderOf(look) * (0.88 + 0.2 * f.x), flour); lean *= 1.0 - 0.45 * flour; hollow *= 1.0 - 0.5 * flour;
    // Lead and copper wiped off on the stone, thickest where the bullet came to rest.
    float wipe = c.lead * smoothstep(1.55, 0.45, r / c.pit + 1.5 * (blot - 0.5) + 0.7 * (m.x - 0.5));
    colour = mix(colour, vec3(0.105, 0.105, 0.112), 0.86 * wipe); s.rough = mix(s.rough, 0.5, wipe); s.metal = 0.35 * wipe;
  }
  s.albedo = colour; s.ao *= 1.0 - 0.55 * hollow;
  return lean;
}
vec3 noiseSlope(vec3 q, float f, float amp) {
  const float e = 0.35; vec3 k = q * f; float n = vnoise(k);
  return -amp / e * (vec3(vnoise(k + vec3(e, 0, 0)), vnoise(k + vec3(0, e, 0)), vnoise(k + vec3(0, 0, e))) - n);
}
/** Sets the finish and returns how the normal leans, in the local frame. */
vec3 layerSurface(inout Surf s, Core c, int layer, vec3 q, float deep, vec3 n, vec3 up) {
  s.metal = 0.0; s.rough = 0.95; s.coat = 0.0;
  if (layer == LAYER_BROKEN) return broken(s, c, lookAt(c, deep + 1.4e-3 * (vnoise(q * 380.0) - 0.5)), q, deep, n, up);
  if (layer == LAYER_BEHIND) { c.known = false; return broken(s, c, uMatId == MAT_TILE ? LOOK_ADHESIVE : LOOK_BASE, q, deep, n, up); }
  if (layer == LAYER_CRUSHED) { vec3 lean = broken(s, c, uMatId, q, deep, n, up); s.albedo = mix(s.albedo, powderOf(uMatId), uMatId == MAT_SKIN || uMatId == MAT_RUBBER ? 0.1 : 0.6); return 0.6 * lean; }
  if (layer == LAYER_PAPER) {
    // Fuzz of the paper's torn plies.
    float f = vnoise(q * vec3(1400.0, 3200.0, 1400.0));
    s.albedo = (uMatId == MAT_CARD ? vec3(0.55, 0.42, 0.27) : vec3(0.62, 0.565, 0.48)) * (0.82 + 0.3 * f);
    return noiseSlope(q, 2400.0, 0.3);
  }
  if (layer == LAYER_BARE) {
    s.albedo = uMatId == MAT_ALU ? vec3(0.90, 0.905, 0.91) : uMatId == MAT_BRASS ? vec3(0.88, 0.70, 0.37) : uMatId == MAT_COPPER ? vec3(0.93, 0.60, 0.46) : vec3(0.56, 0.55, 0.54);
    s.metal = 1.0; s.rough = 0.26 + 0.2 * vnoise(q * 1500.0);
    return noiseSlope(q * vec3(0.3, 1.0, 1.0), 2600.0, 0.10);
  }
  if (layer == LAYER_COPPER) { s.albedo = vec3(0.86, 0.50, 0.34); s.metal = 0.9; s.rough = 0.38; return noiseSlope(q, 3000.0, 0.12); }
  if (layer == LAYER_LEAD) {
    bool metal = uMatId == MAT_STEEL || uMatId == MAT_ALU || uMatId == MAT_BRASS || uMatId == MAT_COPPER;
    s.albedo = metal ? vec3(0.45, 0.46, 0.49) : vec3(0.085, 0.085, 0.09); s.metal = metal ? 0.7 : 0.0; s.rough = metal ? 0.5 : 0.75;
    return noiseSlope(q, 3000.0, 0.12);
  }
  if (layer == LAYER_WOOD) {
    float f = vnoise(q * vec3(60.0, 2300.0, 2300.0)), r = vnoise(q * vec3(8.0, 420.0, 420.0));
    s.albedo = (uMatId == MAT_PLY ? vec3(0.62, 0.44, 0.27) : vec3(0.74, 0.55, 0.33)) * (0.66 + 0.30 * f + 0.22 * r); s.rough = 0.85;
    return vec3(0.0, noiseSlope(q * vec3(0.03, 1.0, 1.0), 1800.0, 0.45).yz);
  }
  if (layer == LAYER_GLASS) { s.albedo = vec3(0.45, 0.62, 0.57); s.rough = 0.2; return vec3(0.0); }
  if (layer == LAYER_THREAD) { s.albedo = uMatId == MAT_KEVLAR ? vec3(0.70, 0.59, 0.24) : uMatId == MAT_WOOL ? vec3(0.66, 0.56, 0.32) : s.albedo * 1.25; return vec3(0.0); }
  if (layer == LAYER_CRACK) { s.albedo *= 0.07; s.ao *= 0.35; return vec3(0.0); }
  return vec3(0.0);
}
