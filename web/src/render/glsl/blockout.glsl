// Stand-in surfaces until the scanned ones arrive.
uniform vec4 uGrain;         // wood grain direction in object space
void proceduralSurface(inout Surf s, vec3 q, vec3 nl, vec3 w) {
  float big = fbm(q * 1.3 + 3.0), mid = fbm(q * 9.0), fine = vnoise(q * 160.0);
  if (uMatId == MAT_CONCRETE) {
    s.albedo *= mix(0.72, 1.12, big) * mix(0.86, 1.1, mid) * (0.94 + 0.12 * fine);
    s.rough = mix(0.62, 0.92, mid);
  } else if (uMatId == MAT_BRICK) {
    vec2 uv = abs(nl.y) > 0.6 ? q.xz : vec2(abs(nl.x) > 0.6 ? q.z : q.x, q.y);
    vec2 g = uv / vec2(0.225, 0.075); g.x += 0.5 * mod(floor(g.y), 2.0);
    vec2 f = abs(fract(g) - 0.5) * vec2(0.225, 0.075); vec2 cell = floor(g);
    float mortar = smoothstep(0.004, 0.007, min(0.1125 - f.x, 0.0375 - f.y));
    vec3 b = mix(vec3(0.36, 0.15, 0.09), vec3(0.50, 0.27, 0.18), hash13(vec3(cell, 3.0)));
    s.albedo = mix(vec3(0.46, 0.43, 0.38), b, mortar) * (0.75 + 0.4 * mid);
    s.n = normalize(s.n + (fine - 0.5) * 0.25);
  } else if (uMatId == MAT_PINE || uMatId == MAT_PLY) {
    vec3 a = abs(uGrain.xyz); vec3 r = q * mix(vec3(60.0), vec3(3.0), a);
    float ring = vnoise(r + vec3(big * 2.0)); s.albedo *= 0.75 + 0.45 * ring; s.rough = 0.6 + 0.2 * ring;
  } else if (uMatId == MAT_TILE) {
    vec2 uv = vec2(abs(nl.x) > 0.6 ? q.z : q.x, q.y) / vec2(0.2, 0.1); vec2 f = abs(fract(uv) - 0.5) * vec2(0.2, 0.1);
    float t = smoothstep(0.001, 0.0022, min(0.1 - f.x, 0.05 - f.y));
    s.albedo = mix(vec3(0.42, 0.40, 0.37), vec3(0.74, 0.76, 0.74) * (0.94 + 0.08 * hash13(vec3(floor(uv), 1.0))), t);
    s.rough = mix(0.9, 0.12, t); s.coat = 0.0;
  } else {
    s.albedo *= 0.88 + 0.2 * mid; s.rough = clamp(s.rough + (mid - 0.5) * 0.25, 0.06, 1.0);
  }
}
