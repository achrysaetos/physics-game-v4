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
#define LAYER_DENT 12
#define LAYER_STRETCHED 13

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
    case MAT_CONCRETE: return Body(vec3(0.212, 0.20, 0.176), vec3(0.40, 0.38, 0.34), 260.0, 0.62, 0.0098, 0.62, vec3(0.115, 0.11, 0.104), vec3(0.45, 0.405, 0.345), 0.95);
    case MAT_BRICK: return Body(vec3(0.38, 0.137, 0.075), vec3(0.60, 0.285, 0.17), 330.0, 0.66, 0.0062, 0.42, vec3(0.20, 0.085, 0.06), vec3(0.72, 0.55, 0.40), 0.95);
    case MAT_PLASTER: return Body(vec3(0.70, 0.685, 0.65), vec3(0.83, 0.815, 0.78), 420.0, 0.34, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.95);
    case LOOK_BASE: return Body(vec3(0.445, 0.41, 0.35), vec3(0.545, 0.505, 0.435), 640.0, 0.52, 0.0018, 0.20, vec3(0.34, 0.30, 0.24), vec3(0.51, 0.47, 0.40), 0.95);
    case LOOK_ADHESIVE: return Body(vec3(0.30, 0.297, 0.285), vec3(0.44, 0.437, 0.42), 520.0, 0.36, 0.0016, 0.35, vec3(0.22, 0.215, 0.20), vec3(0.52, 0.51, 0.475), 0.95);
    case LOOK_CEMENT: return Body(vec3(0.33, 0.327, 0.31), vec3(0.46, 0.455, 0.435), 700.0, 0.22, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.95);
    case MAT_DRYWALL: return Body(vec3(0.72, 0.71, 0.685), vec3(0.83, 0.82, 0.80), 520.0, 0.34, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.95);
    case MAT_PINE: return Body(vec3(0.56, 0.37, 0.19), vec3(0.76, 0.58, 0.36), 700.0, 0.40, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.9);
    case MAT_PLY: return Body(vec3(0.48, 0.32, 0.18), vec3(0.68, 0.50, 0.32), 700.0, 0.40, 0.0, 0.0, vec3(0.0), vec3(0.0), 0.9);
    case MAT_TILE: return Body(vec3(0.64, 0.565, 0.475), vec3(0.72, 0.65, 0.56), 900.0, 0.13, 0.0013, 0.08, vec3(0.42, 0.33, 0.25), vec3(0.78, 0.73, 0.65), 0.9);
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
    float in_ = 1.0 - max(dot(d, d), 1.3 * max(max(abs(d.x + 0.5 * d.y), abs(d.z - 0.4 * d.x)), abs(0.8 * d.y - 0.6 * d.z + 0.2 * d.x)));   // crushed stone: flat sides, corners worn
    if (in_ > g.inside) g = Grit(in_, d, sort);
  }
  return g;
}

/** How much of the brickwork that was hit is joint here and not brick. */
float jointed = 0.0;

/**
 * A broken face. `deep` is metres below the struck face, `up` is the world's up and `n` the face's normal, both in the
 * frame of `q`. Returns how the normal leans.
 */
vec3 broken(inout Surf s, Core c, int look, vec3 q, float deep, vec3 n, vec3 up) {
  Body b = bodyOf(look);
  float px = max(length(dFdx(q)), length(dFdy(q)));
  // Drawn out in depth, or the noise would show on a steep wall as rings, seen from the front.
  vec3 k = ASKEW * vec3(q.xy, 0.4 * q.z) + c.seed * vec3(0.00137, 0.00071, 0.00193), lean = vec3(0.0);
  vec4 a = noised(k * b.coarse), m = vec4(0.5, vec3(0.0)), f = m;
  float seeM = smoothstep(0.9, 0.35, px * b.coarse * 3.1), seeF = smoothstep(0.9, 0.35, px * b.coarse * 8.7);
  if (seeM > 0.0) m = mix(m, noised(k * b.coarse * 3.1 + 5.0), seeM);
  if (seeF > 0.0) f = mix(f, noised(k * b.coarse * 8.7 + 9.0), seeF);
  lean = -b.steep * (a.yzw + 0.85 * m.yzw + 0.7 * f.yzw) * ASKEW;
  float high = 0.46 * a.x + 0.32 * m.x + 0.22 * f.x;
  vec3 colour = mix(b.low, b.high, smoothstep(0.28, 0.72, high)) * mix(0.84, 1.13, 0.55 * vnoise(k * 75.0) + 0.45 * vnoise(k * 240.0 + 3.0));
  s.rough = b.rough;
  float hollow = smoothstep(0.52, 0.24, high);
  if (b.cell > 0.0) {
    Grit g = gritAt(k / b.cell, b.share);
    if (g.inside > 0.0) {
      vec3 stone = mix(b.dark, b.pale, fract(g.sort * 3.7)) * (0.86 + 0.28 * m.x);
      float edge = smoothstep(0.0, 0.16, g.inside);
      // A dark seam where the grain sits in its bed, then its own smoother face.
      colour = mix(colour * 0.62, stone, edge); hollow = mix(max(hollow, 0.7), 0.15 * hollow, edge);
      lean = mix(lean, 0.55 * lean + 0.75 * (g.lean * ASKEW) * (1.0 - g.inside), edge); s.rough = mix(s.rough, 0.72, edge);
    } else if (look == MAT_CONCRETE && px < 0.0012) {
      // Sand and small gravel between the big stones.
      g = gritAt(k / 0.0031 + 7.0, 0.5);
      float edge = smoothstep(0.0, 0.25, g.inside);
      colour = mix(colour, mix(b.dark, b.pale, fract(g.sort * 5.1)) * (0.8 + 0.4 * f.x), 0.8 * edge); hollow = mix(hollow, max(hollow, 0.5), 4.0 * edge * (1.0 - edge));
      lean = mix(lean, 0.5 * lean + 0.8 * (g.lean * ASKEW) * (1.0 - g.inside), edge);
    }
  }
  if (look == MAT_BRICK && jointed > 0.0) colour = mix(colour, mix(vec3(0.30, 0.263, 0.21), vec3(0.51, 0.456, 0.372), smoothstep(0.28, 0.72, high)), jointed);
  if (look == LOOK_BASE && c.known) {
    // A film of the finish coat stays on it in places.
    float film = smoothstep(0.50, 0.78, 0.7 * noised(k * 95.0 + 21.0).x + 0.3 * m.x) * smoothstep(0.75, 0.35, high);
    colour = mix(colour, powderOf(MAT_PLASTER) * 0.92, 0.45 * film);
  }
  if (look == LOOK_ADHESIVE) {
    // Ridges the trowel left, squashed flat on top where the tile sat on them and torn where it held.
    float way = 0.6 + 0.9 * fract(c.seed * 0.137); vec2 comb = vec2(cos(way), sin(way)); vec4 bend = noised(k * 90.0 + 3.0);
    float w = (dot(q.xy, comb) + 0.004 * bend.x) * 2.0 * PI / 0.0105, torn = smoothstep(0.42, 0.62, noised(k * 130.0 + 40.0).x), top = smoothstep(-0.35, 0.25, sin(w));
    lean = mix(lean, 0.25 * lean, top * (1.0 - torn)); lean.xy -= comb * cos(w) * 0.95 * (1.0 - smoothstep(0.2, 0.5, sin(w)));
    hollow = max(hollow, 0.75 * (1.0 - top)); colour *= mix(0.80, mix(1.16, 0.98, torn), top);
  }
  if (c.known && look != MAT_POLYMER && look != MAT_RUBBER && look != MAT_SKIN) {
    float r = length(q.xy), blot = noised(vec3(q.xy * 150.0, c.seed * 0.37)).x;
    // The nose crushed what lay under it to flour, and flour settles on whatever faces up.
    float crushed = smoothstep(2.1, 0.6, r / c.pit + 1.6 * (blot - 0.5) + 0.8 * (high - 0.5)), lies = mix(smoothstep(0.35, 0.95, dot(n, up)), 0.35, abs(up.z)) * smoothstep(0.75, 0.35, high);
    float flour = max(0.55 * crushed, 0.36 * lies);
    // Brick that shows through a coat of plaster only does so where the bullet ground its way in: dull and smeared.
    if (look == MAT_BRICK && int(c.looks.x) != MAT_BRICK) { colour = mix(vec3(0.5 * luma(colour)), 0.5 * colour, 0.75); flour = max(flour, 0.20 + 0.45 * smoothstep(0.35, 0.7, f.x * 0.5 + 0.5 * a.x)); }
    // Most of what fell in came from the coats above.
    colour = mix(colour, mix(powderOf(look), powderOf(int(c.to.x < 0.004 ? c.looks.y : c.looks.x)), 0.6) * (0.88 + 0.2 * f.x), flour); lean *= 1.0 - 0.35 * flour; hollow *= 1.0 - 0.5 * flour;
    // Lead and copper wiped off on the stone, thickest where the bullet came to rest.
    float wipe = mix(c.lead, 1.0, 0.4) * smoothstep(1.75, 0.45, r / c.pit + 1.5 * (blot - 0.5) + 0.9 * (m.x - 0.5));
    colour = mix(colour, vec3(0.075, 0.075, 0.08), 0.88 * wipe); s.rough = mix(s.rough, 0.62, wipe); s.metal = 0.12 * wipe;
  }
  s.albedo = colour; s.ao *= 1.0 - (look == LOOK_BASE ? 0.32 : look == MAT_CONCRETE ? 0.45 : 0.58) * hollow;
  return lean;
}
vec3 noiseSlope(vec3 q, float f, float amp) {
  const float e = 0.35; vec3 k = q * f; float n = vnoise(k);
  return -amp / e * (vec3(vnoise(k + vec3(e, 0, 0)), vnoise(k + vec3(0, e, 0)), vnoise(k + vec3(0, 0, e))) - n);
}
/** The cell of a cracked film that `p` lies in: how far from its border, how far its middle is from the origin, and a number of its own. */
vec3 filmCell(vec2 p, float size, float seed) {
  vec2 k = p / size, b = floor(k); float near = 9.0, next = 9.0; vec2 mid = vec2(0.0); float id = 0.0;
  for (int i = 0; i < 9; i++) {
    vec2 c = b + vec2(i % 3 - 1, i / 3 - 1); vec3 h = hash33(vec3(c, seed)); vec2 m = c + 0.12 + 0.76 * h.xy; float d = distance(m, k);
    if (d < near) { next = near; near = d; mid = m; id = h.z; } else next = min(next, d);
  }
  return vec3(0.5 * (next - near) * size, length(mid) * size, id);
}
/** Metal the bullet bent: paint off in chips round the middle, bright where it was scoured, lead and copper where the bullet broke up. */
vec3 dented(inout Surf s, Core c, vec3 q) {
  float r = length(q.xy); vec2 e = q.xy / max(r, 1e-6); vec3 k = ASKEW * q;
  float n = vnoise(k * 900.0), fine = vnoise(k * 3800.0), scour = mix(vnoise(vec3(e * 26.0, c.seed + r * 260.0)), n, 0.45);
  vec3 lean = vec3(0.0); float bare = 0.0;
  if (uMatId == MAT_STEEL) {
    // Paint comes off in one ragged patch round the middle, and in odd chips a little further out.
    vec2 bent = q.xy + 0.0013 * (vec2(vnoise(k * 620.0 + 3.0), vnoise(k * 620.0 + 19.0)) - 0.5) + 0.0005 * (vec2(vnoise(k * 2100.0 + 3.0), vnoise(k * 2100.0 + 19.0)) - 0.5);
    vec3 f = filmCell(bent, 0.0017, c.seed);
    float reach = 0.74 + 0.5 * vnoise(vec3(e * 2.4, c.seed + 9.0)), off = r / c.radius - reach - 0.16 * (f.z - 0.5);
    float chip = step(0.90, f.z) * step(off, 0.62), gone = max(smoothstep(0.012, -0.012, off), chip * smoothstep(0.00002, 0.00010, f.x));
    // Primer shows along the broken edge of the paint.
    float primer = smoothstep(0.10, 0.02, off + 0.10 * (fine - 0.5));
    s.albedo = mix(s.albedo, vec3(0.42, 0.40, 0.37) * (0.85 + 0.3 * n), 0.85 * primer * (1.0 - gone)); s.coat *= 1.0 - max(primer, gone);
    bare = gone;
  } else bare = smoothstep(1.1, 0.8, r / c.radius + 0.4 * (scour - 0.5));
  vec3 metal = uMatId == MAT_ALU ? vec3(0.86, 0.865, 0.87) : uMatId == MAT_BRASS ? vec3(0.88, 0.70, 0.37) : uMatId == MAT_COPPER ? vec3(0.93, 0.60, 0.46) : vec3(0.50, 0.49, 0.475);
  s.albedo = mix(s.albedo, metal * (0.78 + 0.34 * scour), bare); s.metal = mix(s.metal, 1.0, bare); s.rough = mix(s.rough, 0.30 + 0.22 * n, bare); s.coat *= 1.0 - bare;
  // Scoured outward, so it glints in rays.
  lean += bare * (0.10 * (vec3(scour, n, fine) - 0.5) + vec3(-e.y, e.x, 0.0) * 0.55 * (scour - 0.5));
  // A thin grey ring wiped off on the lip of a hole; a crust with rays where nothing went through.
  // Everything in the crust ran outward, so its grain does too.
  float full = step(0.7, c.lead), t = r / c.pit, ray = vnoise(vec3(e * 5.0, c.seed)), jag = vnoise(vec3(e * 23.0, c.seed + 4.0));
  float run = vnoise(vec3(e * mix(9.0, 34.0, saturate(t)), c.seed + 7.0 + r * 420.0)), thin = vnoise(vec3(e * 60.0, c.seed + 11.0 + r * 800.0));
  float far = mix(1.07 + 0.12 * n, 0.72 + 0.35 * ray + 0.25 * jag, full);
  float crust = smoothstep(far, far - mix(0.16, 0.30, full), t);
  // Past the crust it left in spits, thinner and rarer the further out.
  float spit = vnoise(vec3(e * 24.0, c.seed + 21.0)) * 0.5 + vnoise(vec3(e * 71.0, c.seed + 23.0)) * 0.5, need = mix(0.44, 0.92, pow(saturate((t - 0.6) / (0.5 + 1.9 * ray)), 0.6));
  crust = max(crust, full * smoothstep(need, need + 0.06, spit) * smoothstep(0.25, 0.55, 0.6 * vnoise(vec3(e * 30.0, r * 900.0)) + 0.5 * fine));
  // Jacket: slivers of it in the rays, hardly any in the middle.
  float copper = full * smoothstep(0.52, 0.66, 0.50 * run + 0.42 * thin + 0.10 * smoothstep(0.3, 0.9, t)) * smoothstep(0.35, 0.7, vnoise(vec3(e * 2.2, c.seed + 15.0)));
  s.albedo = mix(s.albedo, mix(mix(vec3(0.12), mix(vec3(0.10), vec3(0.50, 0.50, 0.51), run) * (0.7 + 0.5 * fine) * mix(0.55, 1.15, smoothstep(0.15, 0.9, t)), full), vec3(0.66, 0.38, 0.23), copper), crust);
  s.metal = mix(s.metal, 0.35 + 0.4 * full, crust); s.rough = mix(s.rough, 0.40 + 0.3 * fine, crust); s.coat *= 1.0 - crust;
  return lean + crust * full * 0.10 * (vec3(run, fine, thin) - 0.5) + crust * full * noiseSlope(k, 1500.0, 0.12) * ASKEW;
}
/** Sets the finish and returns how the normal leans, in the local frame. */
vec3 layerSurface(inout Surf s, Core c, int layer, vec3 q, float deep, vec3 n, vec3 up) {
  if (layer == LAYER_DENT) return dented(s, c, q);
  if (layer == LAYER_STRETCHED) {
    // Plastic goes pale where it was drawn thin. Skin and rubber only bruise.
    bool dark = uMatId == MAT_SKIN || uMatId == MAT_RUBBER || uMatId == MAT_SOLE;
    s.albedo = dark ? s.albedo * 0.7 : mix(s.albedo, vec3(0.80), 0.13 + 0.17 * s.albedo.g); s.rough = mix(s.rough, 0.7, 0.6); s.coat *= 0.4; return vec3(0.0);
  }
  s.metal = 0.0; s.rough = 0.95; s.coat = 0.0;
  if (layer == LAYER_BROKEN) return broken(s, c, lookAt(c, deep + min(1.4e-3, 0.4 * c.to.x) * (vnoise(ASKEW * q * 380.0) - 0.03 + 0.8 * (vnoise(ASKEW * q * 1500.0) - 0.5))), q, deep, n, up);
  if (layer == LAYER_BEHIND) { s.albedo = vec3(0.022, 0.021, 0.020); s.ao *= 0.35; return vec3(0.0); }
  bool pressed = layer == LAYER_CRUSHED && (uMatId == MAT_PINE || uMatId == MAT_PLY);
  if (layer == LAYER_CRUSHED && !pressed) { vec3 lean = broken(s, c, uMatId, q, deep, n, up); s.albedo = mix(s.albedo, powderOf(uMatId), uMatId == MAT_SKIN || uMatId == MAT_RUBBER ? 0.1 : 0.6); return 0.6 * lean; }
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
  if (layer == LAYER_WOOD || pressed) {
    float f = vnoise(q * vec3(60.0, 2300.0, 2300.0)), r = vnoise(q * vec3(8.0, 420.0, 420.0));
    s.albedo = (uMatId == MAT_PLY ? vec3(0.62, 0.44, 0.27) : vec3(0.74, 0.55, 0.33)) * (0.66 + 0.30 * f + 0.22 * r) * (pressed ? vec3(0.30, 0.32, 0.36) : vec3(1.0)); s.rough = 0.85;
    return vec3(0.0, noiseSlope(q * vec3(0.03, 1.0, 1.0), 1800.0, 0.45).yz);
  }
  if (layer == LAYER_GLASS) { s.albedo = vec3(0.45, 0.62, 0.57); s.rough = 0.2; return vec3(0.0); }
  if (layer == LAYER_THREAD) { s.albedo = uMatId == MAT_KEVLAR ? vec3(0.70, 0.59, 0.24) : uMatId == MAT_WOOL ? vec3(0.66, 0.56, 0.32) : s.albedo * 1.25; return vec3(0.0); }
  if (layer == LAYER_CRACK) { s.albedo *= 0.2; s.ao *= 0.4; return vec3(0.0); }
  return vec3(0.0);
}
