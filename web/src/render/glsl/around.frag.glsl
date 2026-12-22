layout(location = 0) out vec4 o;     // see lightAround
uniform sampler2D uLight, uAir, gAlbedo;
uniform vec2 uCells;
void main() {
  vec2 size = vec2(textureSize(uLight, 0)), cells = uCells; float level = floor(gl_FragCoord.x / cells.x);
  vec2 cell = vec2(gl_FragCoord.x - level * cells.x, gl_FragCoord.y) / cells;
  vec3 sum = vec3(0.0); float all = 0.0;
  for (int y = 0; y < 6; y++) for (int x = 0; x < 6; x++) {
    vec2 d = (vec2(x, y) - 2.5) / 2.5, uv = cell + d * 1.4 / cells;
    if (any(lessThan(uv, vec2(0.0))) || any(greaterThan(uv, vec2(1.0)))) continue;
    float own = paper(texelFetch(gAlbedo, ivec2(uv * size), 0).rgb), l = lightThrough(texelFetch(uLight, ivec2(uv * size), 0).r, textureLod(uAir, uv, 0.0), own), g = exp(-1.6 * dot(d, d));
    float w = g * max(1.0 - abs(levelOf(l) - level), 0.0);
    all += g;
    if (w > 0.0) sum += vec3(1.0, l, log2(own)) * w;
  }
  o = vec4(sum / max(all, 1e-4), 1.0);
}
