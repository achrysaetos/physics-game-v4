in vec2 vUv; layout(location = 0) out vec4 o;
uniform sampler2D uSource; uniform float uFirst;
vec3 s(vec2 d) {
  vec3 c = textureLod(uSource, vUv + d / vec2(textureSize(uSource, 0)), 0.0).rgb;
  if (uFirst > 0.5) c *= freed(luma(c));
  return uFirst > 0.5 ? c / (1.0 + 0.25 * luma(c)) : c;
}
void main() {
  vec3 c = s(vec2(0)) * 0.125 + (s(vec2(-2, 2)) + s(vec2(2, 2)) + s(vec2(-2, -2)) + s(vec2(2, -2))) * 0.03125
    + (s(vec2(0, 2)) + s(vec2(-2, 0)) + s(vec2(2, 0)) + s(vec2(0, -2))) * 0.0625
    + (s(vec2(-1, 1)) + s(vec2(1, 1)) + s(vec2(-1, -1)) + s(vec2(1, -1))) * 0.125;
  o = vec4(uFirst > 0.5 ? c / max(1.0 - 0.25 * luma(c), 0.02) : c, 1.0);
}
