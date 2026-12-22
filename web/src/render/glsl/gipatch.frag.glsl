// Radiosity of the room's shell, one texel per patch: light arriving directly, plus what the last
// probe solution brings, times the wall's colour.
in vec2 vUv;
layout(location = 0) out vec4 oB;
uniform sampler2D uPatches;     // rows: centre, area | normal, emission share | colour | tangent half-extent, bitangent half-extent
uniform sampler2D uLast;
uniform float uBounce;
uniform int uSource;            // 0 sun and sky, 1 flash
uniform vec3 uSkyL;
uniform samplerCube uFlashDistance;
uniform vec3 uFlashPos, uFlashI;
void main() {
  int i = int(gl_FragCoord.x);
  vec4 a = texelFetch(uPatches, ivec2(i, 0), 0), b = texelFetch(uPatches, ivec2(i, 1), 0), c = texelFetch(uPatches, ivec2(i, 2), 0), d = texelFetch(uPatches, ivec2(i, 3), 0);
  vec3 n = b.xyz, t = abs(n.y) > 0.5 ? vec3(1, 0, 0) : normalize(cross(vec3(0, 1, 0), n)), s = cross(n, t);
  vec3 e = vec3(0.0);
  for (int y = 0; y < 5; y++) for (int x = 0; x < 5; x++) {
    vec2 o = (vec2(x, y) + 0.5) / 2.5 - 1.0;
    vec3 p = a.xyz + t * o.x * d.x + s * o.y * d.y + n * 0.02;
    if (uSource == 0) e += uSunE * max(dot(n, uSunDir), 0.0) * sunHard(p);
    else {
      vec3 l = uFlashPos - p; float r = length(l);
      float seen = step(r, textureLod(uFlashDistance, -l, 0.0).r + 0.05);
      e += seen * uFlashI * max(dot(n, l / r), 0.0) / max(r * r, 0.02);
    }
  }
  e /= 25.0;
  if (uBounce > 0.0) e += giIrradiance(uLast, a.xyz, n);
  vec3 B = c.rgb * e / PI * (1.0 - b.w);
  if (uSource == 0) B += uSkyL * b.w;
  oB = vec4(B, 1.0);
}
