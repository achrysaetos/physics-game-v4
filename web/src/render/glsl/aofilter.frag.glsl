layout(location = 0) out vec4 oAo;   // as it came, without the noise
uniform sampler2D uRaw;
void main() {
  ivec2 c = ivec2(gl_FragCoord.xy), last = textureSize(uRaw, 0) - 1;
  vec4 here = texelFetch(uRaw, c, 0); vec3 n = octDecode(here.zw);
  // Slope of the surface in half-res texels, so that floors seen at a slant keep their neighbours.
  float zx = texelFetch(uRaw, clamp(c + ivec2(1, 0), ivec2(0), last), 0).g - texelFetch(uRaw, clamp(c - ivec2(1, 0), ivec2(0), last), 0).g;
  float zy = texelFetch(uRaw, clamp(c + ivec2(0, 1), ivec2(0), last), 0).g - texelFetch(uRaw, clamp(c - ivec2(0, 1), ivec2(0), last), 0).g;
  vec2 grad = clamp(vec2(zx, zy) * 0.5, vec2(-0.05), vec2(0.05));
  float sum = 0.0, wsum = 1e-4;
  for (int y = -2; y <= 2; y++) for (int x = -2; x <= 2; x++) {
    vec4 s = texelFetch(uRaw, clamp(c + ivec2(x, y), ivec2(0), last), 0);
    float w = exp(-60.0 * abs(s.g - here.g - dot(grad, vec2(x, y))) - 4.0 * (1.0 - dot(octDecode(s.zw), n)) - 0.22 * float(x * x + y * y));
    sum += s.r * w; wsum += w;
  }
  oAo = vec4((sum + here.r * 1e-4) / wsum, here.gba);
}
