// Which patches each probe sees past the partition, the column and the landing. Solved once a room.
in vec2 vUv;
layout(location = 0) out vec4 oSeen;
uniform sampler2D uPatches;
uniform vec4 uSlabLo[16], uSlabHi[16];
uniform int uSlabs;
void main() {
  ivec2 px = ivec2(gl_FragCoord.xy), n = ivec2(uGiCells.xy);
  vec3 cell = vec3(px.y % n.x, (px.y / n.x) % n.y, px.y / (n.x * n.y));
  vec3 p = uGiMin + cell / uGiPerMetre;
  vec4 a = texelFetch(uPatches, ivec2(px.x, 0), 0), b = texelFetch(uPatches, ivec2(px.x, 1), 0), e = texelFetch(uPatches, ivec2(px.x, 3), 0);
  vec3 t = abs(b.y) > 0.5 ? vec3(1, 0, 0) : normalize(cross(vec3(0, 1, 0), b.xyz + vec3(0, 0, 1e-9))), s = cross(b.xyz, t);
  float open = 0.0;
  for (int k = 0; k < 4; k++) {
    vec2 o = vec2(k & 1, k >> 1) - 0.5;
    vec3 q = a.xyz + b.xyz * 0.01 + t * o.x * e.x + s * o.y * e.y, d = q - p, inv = 1.0 / (d + vec3(equal(d, vec3(0.0))) * 1e-6);
    bool hit = false;
    for (int i = 0; i < uSlabs; i++) {
      vec3 u = (uSlabLo[i].xyz - p) * inv, v = (uSlabHi[i].xyz - p) * inv, near = min(u, v), far = max(u, v);
      float t0 = max(max(near.x, near.y), near.z), t1 = min(min(far.x, far.y), far.z);
      if (t0 < t1 && t0 > 0.0 && t0 < 1.0) { hit = true; break; }
    }
    if (!hit) open += 0.25;
  }
  oSeen = vec4(open);
}
