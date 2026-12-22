// Gathers the patches into L1 spherical harmonics at each probe.
in vec2 vUv;
layout(location = 0) out vec4 oSh;
uniform sampler2D uPatches, uRadiosity, uSeen;
uniform int uPatchCount;
void main() {
  ivec2 px = ivec2(gl_FragCoord.xy), n = ivec2(uGiCells.xz);
  int band = px.y / n.y;
  vec3 cell = vec3(px.x % n.x, px.x / n.x, px.y % n.y);
  vec3 p = uGiMin + cell / uGiPerMetre;
  int row = (px.y % n.y) * n.x * int(uGiCells.y) + px.x;
  vec4 sh = vec4(0.0); float total = 0.0;
  for (int i = 0; i < uPatchCount; i++) {
    vec4 a = texelFetch(uPatches, ivec2(i, 0), 0); vec3 pn = texelFetch(uPatches, ivec2(i, 1), 0).xyz;
    vec3 d = a.xyz - p; float r2 = dot(d, d); d *= inversesqrt(r2);
    float c = max(-dot(d, pn), 0.0);
    float omega = a.w * c / (r2 + a.w * c / 6.2831853) * texelFetch(uSeen, ivec2(i, row), 0).r;     // stays finite next to a patch
    float L = texelFetch(uRadiosity, ivec2(i, 0), 0)[band];
    sh += L * omega * vec4(1.0, 3.0 * d); total += omega;
  }
  // Something closes off every direction, so the solid angles must add up to the whole sphere.
  oSh = sh / max(total, 1e-3);
}
