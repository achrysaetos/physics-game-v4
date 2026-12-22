#ifdef BLOOD
in vec3 vRest;
in vec3 vNormalRest;
uniform sampler2D uBlood;    // atlas of patches: soaked, film mm, dryness
uniform int uPerson;
vec3 bump(vec3 n, vec3 p, float h) {
  vec3 px = dFdx(p), py = dFdy(p), a = cross(py, n), b = cross(n, px);
  float det = dot(px, a);
  // Seen edge on, the pixel spans no surface to tilt.
  return abs(det) < 1e-14 ? n : normalize(abs(det) * n - sign(det) * (dFdx(h) * a + dFdy(h) * b));
}
/** Holes in cloth and skin, and the blood round them. */
void bleed(inout Surf s, int seg, bool skin) {
  int n = woundCount(uPerson);
  if (n == 0) return;
  float soak = 0.0, film = 0.0, dry = 0.0, h = 0.0, core = 0.0, ring = 0.0;
  for (int i = 0; i < n; i++) {
    Wound w = woundAt(uPerson, i);
    if (!reaches(w, seg)) continue;
    vec2 at = unroll(w, vRest);
    float edge = max(abs(at.x), abs(at.y)), faces = w.limb > 0.0 ? 1.0 : smoothstep(w.kind == 2 ? -0.85 : -0.05, w.kind == 2 ? -0.2 : 0.25, dot(vNormalRest, w.out_));
    if (edge > PATCH_HALF - 0.004 || faces <= 0.0) continue;
    if (w.patch_ >= 0) {
      vec2 tile = vec2(w.patch_ % PATCH_GRID, w.patch_ / PATCH_GRID);
      // Threads carry it unevenly: the edge is ragged at the size of a few of them.
      vec3 q = vRest * 260.0;
      if (!skin) at += 0.0042 * (vec2(vnoise(q), vnoise(q + 40.0)) - 0.5) + 0.0016 * (vec2(vnoise(q * 3.6), vnoise(q * 3.6 + 40.0)) - 0.5);
      vec4 b = textureLod(uBlood, (tile + at / (2.0 * PATCH_HALF) + 0.5) / float(PATCH_GRID), 0.0) * faces * (1.0 - smoothstep(PATCH_HALF - 0.05, PATCH_HALF - 0.005, edge));
      if (b.x + b.y > soak + film) dry = b.z;
      soak = max(soak, b.x); film = max(film, b.y);
    }
    if (w.kind < 2) {
      float r = length(unroll(w, vRest)), ragged = vnoise(vec3(unroll(w, vRest) / max(r, 1e-5) * 2.2, w.seed * 91.0)) - 0.5;
      // Cloth tears wider than the bullet, and round the hole it is black from what it wiped off.
      float open = w.hole * (w.kind == 0 ? 1.15 + 0.5 * ragged : 1.0 + 1.2 * ragged), wide = w.hole * (w.kind == 0 ? 1.8 : 1.7);
      float c = (1.0 - smoothstep(open * 0.8, open * 1.1, r)) * step(0.0, dot(vNormalRest, w.out_));
      core = max(core, c); ring = max(ring, (1.0 - smoothstep(wide * 0.85, wide * 1.3, r)) * step(0.0, dot(vNormalRest, w.out_)));
      h -= 0.0012 * (1.0 - smoothstep(open * 0.6, wide * 1.2, r));
    }
  }
  if (soak + film + ring <= 0.001) return;
  if (skin) {
    s.albedo *= mix(vec3(1.0), vec3(0.5, 0.22, 0.18), ring);
    // Thin blood is a red glass over the skin, thick blood nearly black.
    vec3 through = exp(-film * vec3(9.0, 44.0, 46.0));
    float cover = smoothstep(0.004, 0.03, film);
    s.albedo = s.albedo * through + (1.0 - through) * mix(vec3(0.090, 0.0034, 0.0028), vec3(0.040, 0.006, 0.004), dry);
    s.rough = mix(s.rough, mix(0.13, 0.5, dry), cover);
    h += 1e-3 * film * (1.0 - 0.6 * dry);
  } else {
    s.albedo *= 1.0 - 0.72 * ring;
    float thread = vnoise(vRest * 900.0) - 0.5, k = smoothstep(0.03, 0.34, soak + 0.12 * thread * step(0.01, soak));
    float deep = k * mix(0.62, 1.0, smoothstep(0.2, 0.85, soak));
    // Soaked cloth lets light in and little of it out again. Drying it turns lighter and browner, darkest at the rim.
    float rim = k * (1.0 - smoothstep(0.30, 0.42, soak)) * dry;
    vec3 dye = mix(vec3(0.105, 0.008, 0.008), vec3(0.17, 0.026, 0.018), dry) * (1.0 - 0.35 * rim);
    // Blood is a pigment too, a tenth of the red light comes back out of it: on black wool the blot is red, on red wool only darker.
    float dark = 1.0 - smoothstep(0.015, 0.09, s.albedo.r);
    s.albedo = s.albedo * mix(vec3(1.0), dye, deep) + deep * dark * mix(vec3(0.105, 0.0042, 0.0034), vec3(0.042, 0.0066, 0.0044), dry);
    s.rough = mix(s.rough, 0.55, deep * soak * (1.0 - dry) * 0.75);
    float cover = smoothstep(0.20, 0.60, film);
    s.albedo = mix(s.albedo, mix(vec3(0.085, 0.0030, 0.0025), vec3(0.036, 0.005, 0.0035), dry), cover);
    s.rough = mix(s.rough, mix(0.40, 0.5, dry), cover);
    h += 1e-3 * film * (1.0 - 0.5 * dry);
  }
  s.albedo = mix(s.albedo, vec3(0.011, 0.0013, 0.0010), core); s.ao *= 1.0 - 0.8 * core;
  s.rough = mix(s.rough, 0.35, core);
  s.n = bump(s.n, vPos, h);
}
#endif
