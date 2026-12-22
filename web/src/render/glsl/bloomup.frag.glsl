in vec2 vUv; layout(location = 0) out vec4 o;
uniform sampler2D uSource; uniform float uWeight;
void main() {
  vec2 t = 1.0 / vec2(textureSize(uSource, 0)); vec3 c = vec3(0.0);
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++)
    c += textureLod(uSource, vUv + vec2(x, y) * t, 0.0).rgb * float((2 - abs(x)) * (2 - abs(y))) / 16.0;
  o = vec4(c * uWeight, 1.0);
}
