// Holds back large bright areas, as a printer burns in a window: where the light is a stop above white paper in the shade it is
// drawn in to a quarter. It goes by the light and not by the brightness, so a dark thing in the sun stays as dark beside the floor.
const float KNEE = 1.0, SLOPE = 0.26;
uniform float uHold;         // 0 leaves all as bright as it is
float over(float light) { return min(log2(1.0 + exp2(3.0 * (light - KNEE))) / 3.0, 3.6); }   // whatever outshines plaster in the sun is a light, and stays one
/** Log2 of the light, held back, that a picture of the whole room has in its middle. */
const float REST = 0.15;
/** Log2 of the light on a surface with this much air before it. The air's own light counts as if the surface threw it back, or haze would wash out what is dark. */
float lightThrough(float e, vec4 air, float own) { return log2(max(e * air.a + luma(air.rgb) / max(own, 0.03), 1e-4)); }
/** For what is drawn over the finished surfaces, held back by its own light. `a` is how much it hides, `most` stops at most. */
vec3 eased(vec3 c, float a, float most) { return c * exp2(-(1.0 - SLOPE) * uHold * min(over(log2(max(luma(c), 1e-6) / max(a, 1e-4))), most)); }
/** About how many times brighter something this bright was before. */
float freed(float y) { return exp2((1.0 - SLOPE) * uHold * clamp((log2(max(y, 1e-6)) - 0.3) / SLOPE, 0.0, 3.6)); }

// The light around each spot of the picture, sorted by how strong it is, so that sun and shade beside each other never mix.
const int LEVELS = 6;
const float LOWEST = -1.0, STOPS = 1.5;
float levelOf(float light) { return clamp((light - LOWEST) / STOPS, 0.0, float(LEVELS - 1)); }
/** Share of the picture around `uv` that has about this light, times log2 of that light, times log2 of how light its own colour is. */
vec3 lightAround(sampler2D map, vec2 uv, float light) {
  vec2 size = vec2(textureSize(map, 0)); float wide = size.x / float(LEVELS), k = levelOf(light), b = min(floor(k), float(LEVELS - 2));
  vec2 at = vec2(clamp(uv.x * wide, 0.5, wide - 0.5), uv.y * size.y);
  return mix(textureLod(map, vec2(at.x + b * wide, at.y) / size, 0.0).rgb, textureLod(map, vec2(at.x + (b + 1.0) * wide, at.y) / size, 0.0).rgb, k - b);
}
/** What to multiply a surface with: its light, log2 of its brightness, log2 of how light its own colour is. */
float held(sampler2D map, vec2 uv, float light, float y, float own) {
  vec3 s = lightAround(map, uv, light) + vec3(1.0, light, own) * 0.02;
  float base = s.y / s.x, much = over(base);
  // The film's own shoulder flattens what is left of the detail up there, so it is given a little more.
  return exp2(uHold * (-(1.0 - SLOPE) * much + 0.6 * clamp(y - base - s.z / s.x, -1.0, 1.0) * min(much / 3.0, 1.0)));
}
