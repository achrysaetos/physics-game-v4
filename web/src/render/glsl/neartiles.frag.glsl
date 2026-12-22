in vec2 vUv; layout(location = 0) out vec4 o;
uniform sampler2D uSource;
uniform float uTile;
/** The widest blur circle of anything in front of the focus that could reach into this tile, in output pixels. */
void main() {
  ivec2 mid = ivec2((floor(gl_FragCoord.xy) + 0.5) * uTile), hi = textureSize(uSource, 0) - 1; float a = 0.0;
  for (int y = -6; y <= 6; y++) for (int x = -6; x <= 6; x++) a = min(a, texelFetch(uSource, clamp(mid + ivec2(vec2(x, y) * uTile * 0.3), ivec2(0), hi), 0).a);
  o = vec4(-a);
}
