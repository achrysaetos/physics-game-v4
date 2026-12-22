#define GR_DUST 0
#define GR_CRUMB 1
#define GR_SPLINTER 2
#define GR_SPARK 3
#define GR_FIBRE 4
#define GR_MIST 5
#define GR_SMOKE 6
#define GR_WISP 7
/** Fresh powder of a material: paler than the material, because every grain scatters. */
vec3 powder(int mat) {
  switch (mat) {
    case MAT_BRICK: return vec3(0.52, 0.235, 0.15);
    case MAT_PLASTER: return vec3(0.87, 0.855, 0.82);
    case MAT_DRYWALL: return vec3(0.80, 0.785, 0.75);
    case MAT_PINE: case MAT_PLY: return vec3(0.68, 0.51, 0.32);
    case MAT_TILE: return vec3(0.72, 0.60, 0.51);
    case MAT_CARD: return vec3(0.55, 0.42, 0.28);
    case MAT_CLOTH: return vec3(0.42, 0.42, 0.45);
    case MAT_SKIN: return vec3(0.22, 0.012, 0.008);
    case MAT_KEVLAR: return vec3(0.62, 0.52, 0.20);
    case MAT_WOOL: return vec3(0.60, 0.51, 0.30);
    case MAT_RUBBER: case MAT_SOLE: case MAT_POLYMER: return vec3(0.10);
    case MAT_STEEL: case MAT_ALU: return vec3(0.34, 0.33, 0.32);
    case MAT_BRASS: case MAT_COPPER: return vec3(0.62, 0.40, 0.24);
    case MAT_LEAD: return vec3(0.22, 0.22, 0.24);
    case MAT_SHELL: return vec3(0.66, 0.64, 0.60);
    case MAT_GLASS_T: case MAT_GLASS_A: return vec3(0.72, 0.78, 0.76);
  }
  return vec3(0.60, 0.575, 0.53);
}
