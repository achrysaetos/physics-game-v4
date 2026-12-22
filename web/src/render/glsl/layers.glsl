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
uniform int uMatId;
struct Surf {
  vec3 p, n;        // world
  vec3 albedo;
  float rough, metal, ao, coat;
};

vec3 brokenAlbedo(vec3 q) {
  float n = vnoise(q * 900.0), g = vnoise(q * 2600.0 + 5.0);
  switch (uMatId) {
    case MAT_CONCRETE: {
      // Cement paste round sand and gravel, some of it broken through.
      float stone = smoothstep(0.60, 0.66, vnoise(q * 170.0 + 3.0));
      vec3 paste = vec3(0.50, 0.485, 0.45) * (0.86 + 0.28 * n), gravel = mix(vec3(0.30, 0.28, 0.26), vec3(0.46, 0.41, 0.34), vnoise(q * 90.0));
      return mix(paste, gravel * (0.9 + 0.2 * g), stone);
    }
    case MAT_BRICK: return mix(vec3(0.50, 0.20, 0.11), vec3(0.62, 0.31, 0.19), n) * (0.88 + 0.24 * g);
    case MAT_PLASTER: return vec3(0.74, 0.715, 0.66) * (0.88 + 0.2 * n);
    case MAT_DRYWALL: return vec3(0.80, 0.79, 0.765) * (0.92 + 0.12 * g);
    case MAT_PINE: return mix(vec3(0.62, 0.43, 0.24), vec3(0.76, 0.58, 0.36), n);
    case MAT_PLY: return mix(vec3(0.54, 0.38, 0.23), vec3(0.68, 0.50, 0.32), n);
    case MAT_TILE: return vec3(0.66, 0.50, 0.40) * (0.9 + 0.2 * n);
    case MAT_POLYMER: return vec3(0.10, 0.10, 0.105);
    case MAT_RUBBER: case MAT_SOLE: return vec3(0.045, 0.045, 0.048) * (0.8 + 0.4 * n);
    case MAT_CARD: return vec3(0.52, 0.39, 0.25) * (0.88 + 0.24 * n);
    case MAT_SKIN: return vec3(0.24, 0.035, 0.03);
    case MAT_WOOL: return vec3(0.60, 0.50, 0.26);
    case MAT_KEVLAR: return vec3(0.52, 0.43, 0.16);
    case MAT_SHELL: return vec3(0.62, 0.60, 0.56);
  }
  return vec3(0.5);
}
vec3 noiseSlope(vec3 q, float f, float amp) {
  const float e = 0.35; vec3 k = q * f; float n = vnoise(k);
  return -amp / e * (vec3(vnoise(k + vec3(e, 0, 0)), vnoise(k + vec3(0, e, 0)), vnoise(k + vec3(0, 0, e))) - n);
}
/** Sets the finish and returns how the normal leans, in the local frame. */
vec3 layerSurface(inout Surf s, int layer, vec3 q) {
  s.metal = 0.0; s.rough = 0.95; s.coat = 0.0;
  if (layer == LAYER_BROKEN) {
    s.albedo = brokenAlbedo(q);
    if (uMatId == MAT_POLYMER || uMatId == MAT_SHELL) s.rough = 0.6;
    float f = uMatId == MAT_CONCRETE || uMatId == MAT_BRICK ? 190.0 : 330.0;
    return noiseSlope(q, f, 0.30) + noiseSlope(q + 0.7, f * 2.7, 0.16) + noiseSlope(q + 0.3, f * 7.1, 0.10);
  }
  if (layer == LAYER_CRUSHED) { s.albedo = mix(brokenAlbedo(q), vec3(0.76, 0.745, 0.71), uMatId == MAT_SKIN || uMatId == MAT_RUBBER ? 0.1 : 0.6); return noiseSlope(q, 1500.0, 0.2); }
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
  if (layer == LAYER_BEHIND) { s.albedo = (uMatId == MAT_TILE ? vec3(0.47, 0.455, 0.42) : vec3(0.50, 0.44, 0.36)) * (0.85 + 0.3 * vnoise(q * 500.0)); return noiseSlope(q, 700.0, 0.3); }
  if (layer == LAYER_CRACK) { s.albedo *= 0.07; s.ao *= 0.35; return vec3(0.0); }
  return vec3(0.0);
}
