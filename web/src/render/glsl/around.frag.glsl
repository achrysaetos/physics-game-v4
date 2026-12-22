in vec2 vUv; layout(location = 0) out vec4 o;
uniform sampler2D uSource, gAlbedo;
/** Around this spot: log2 of the light that falls on things, and log2 of how light their own colour is. */
void main() {
  vec2 step1 = 1.0 / vec2(textureSize(uSource, 0)) / 4.0; float a = 0.0; vec4 air = vec4(0.0);
  for (int y = 0; y < 4; y++) for (int x = 0; x < 4; x++) {
    vec2 uv = vUv + (vec2(x, y) - 1.5) * step1;
    a += paper(textureLod(gAlbedo, uv, 0.0).rgb) / 16.0; air += airborne(uv) / 16.0;
  }
  o = vec4(log2(max(behind(luma(textureLod(uSource, vUv, 0.0).rgb), air), 1e-4) / a), log2(a), 0.0, 1.0);
}
