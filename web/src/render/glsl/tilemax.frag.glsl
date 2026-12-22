in vec2 vUv;
layout(location = 0) out vec4 o;
uniform sampler2D uSource;
uniform float uStage, uShutter, uTile;
void main() {
  vec2 best = vec2(0.0); float m = -1.0;
  if (uStage < 0.5) {
    ivec2 base = ivec2(gl_FragCoord.xy) * int(uTile), hi = textureSize(uSource, 0) - 1;
    for (int y = 0; y < 5; y++) for (int x = 0; x < 5; x++) {
      vec2 v = texelFetch(uSource, min(base + ivec2(x, y) * int(uTile) / 5 + 1, hi), 0).xy * uShutter;
      float l = dot(v * uRes.xy, v * uRes.xy); if (l > m) { m = l; best = v; }
    }
  } else {
    ivec2 hi = textureSize(uSource, 0) - 1;
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
      vec2 v = texelFetch(uSource, clamp(ivec2(gl_FragCoord.xy) + ivec2(x, y), ivec2(0), hi), 0).xy;
      float l = dot(v, v); if (l > m) { m = l; best = v; }
    }
  }
  o = vec4(best, 0.0, 0.0);
}
