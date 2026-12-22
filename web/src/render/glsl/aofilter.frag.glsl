in vec2 vUv;
layout(location = 0) out vec4 oAo;
uniform sampler2D gDepth, uRaw;
void main() {
  float z = linearDepth(textureLod(gDepth, vUv, 0.0).r);
  vec2 size = vec2(textureSize(uRaw, 0));
  ivec2 c = ivec2(floor(vUv * size));
  // Slope of the surface in half-res texels, so that floors seen at a slant keep their neighbours.
  float zx = texelFetch(uRaw, clamp(c + ivec2(1, 0), ivec2(0), ivec2(size) - 1), 0).g - texelFetch(uRaw, clamp(c - ivec2(1, 0), ivec2(0), ivec2(size) - 1), 0).g;
  float zy = texelFetch(uRaw, clamp(c + ivec2(0, 1), ivec2(0), ivec2(size) - 1), 0).g - texelFetch(uRaw, clamp(c - ivec2(0, 1), ivec2(0), ivec2(size) - 1), 0).g;
  vec2 grad = clamp(vec2(zx, zy) * 0.5, vec2(-0.05), vec2(0.05));
  float sum = 0.0, wsum = 1e-4, fallback = 0.0;
  for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++) {
    vec2 s = texelFetch(uRaw, clamp(c + ivec2(x, y), ivec2(0), ivec2(size) - 1), 0).rg;
    float e = abs(s.g - z - dot(grad, vec2(x, y)));
    float w = exp(-e * 60.0) * exp(-0.22 * float(x * x + y * y));
    sum += s.r * w; wsum += w; fallback += s.r / 25.0;
  }
  oAo = vec4(wsum > 0.02 ? sum / wsum : fallback, 0.0, 0.0, 1.0);
}
