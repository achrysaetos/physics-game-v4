// Sun visibility and probe volumes, shared by every pass that lights something.
uniform sampler2D uSunDepth;
uniform sampler2D uSunGlass;   // depth of a pane inside the room, what it lets through, what the shop front lets through
uniform mat4 uSunMatrix;       // world to [0,1]^3 of the shadow map
uniform vec4 uSunScale;        // uv per metre x, y; metres of depth; texel in metres
uniform vec3 uSunDir;          // toward the sun
uniform vec3 uSunRight, uSunUp;
#ifdef OUTSIDE
uniform mat4 uGlassMatrix;     // the shop's own map, which its panes are drawn in; the one above follows the picture
uniform vec4 uGlassScale;
uniform sampler2D uSunFar;     // the whole street at a few centimetres a texel, for what lies beside the map above
uniform mat4 uFarMatrix;
uniform vec3 uOutMin, uOutCells;   // the street's grid of probes; its rows follow the room's in the atlas
uniform float uOutPerMetre;
#define STREET 100.0           // added to y of a coordinate in that grid
#define SUN_TEXEL uSunScale.w
#define THROUGH_GLASS (outdoors(p) ? 1.0 : sunGlassSoft((uGlassMatrix * vec4(p, 1.0)).xyz, p, phi))
#else
#define uGlassScale uSunScale
#define SUN_TEXEL 0.0016
#define THROUGH_GLASS sunGlassSoft(c, p, phi)
#endif
uniform vec3 uSunE;            // exposed irradiance on a surface facing the sun, before any glass
uniform vec3 uSkyE;            // exposed mean radiance of the street sky

uniform sampler2D uGi;         // probe atlas: nx*ny by nz*3; rows of R, G, B; texel = mean radiance, 3 * mean of radiance times direction
uniform sampler2D uFlashGi;
uniform vec3 uGiMin;
uniform vec3 uGiCells;
uniform float uGiPerMetre;
uniform vec4 uGiWall;          // plane x of the partition, and the z it starts at
uniform float uFlashOn;

#define SUN_TAN 0.00465
#define OUTDOORS -6.35       // west of the shop front's glass

vec4 giTexel(sampler2D atlas, vec3 g, float band) {
#ifdef OUTSIDE
  bool street = g.y > STREET - 1.0; vec3 cells = street ? uOutCells : uGiCells; float row = street ? uGiCells.z * 3.0 : 0.0;
  vec2 all = vec2(textureSize(atlas, 0));
  // The light of a flash is only solved for the room.
  if (row >= all.y) return vec4(0.0);
  if (street) g.y -= STREET;
  float f0 = floor(g.y), f1 = min(f0 + 1.0, cells.y - 1.0);
  vec2 o = vec2(g.x + 0.5, row + g.z + 0.5 + band * cells.z);
  return mix(textureLod(atlas, (o + vec2(f0 * cells.x, 0.0)) / all, 0.0), textureLod(atlas, (o + vec2(f1 * cells.x, 0.0)) / all, 0.0), g.y - f0);
#endif
  float y0 = floor(g.y), fy = g.y - y0, y1 = min(y0 + 1.0, uGiCells.y - 1.0);
  vec2 size = vec2(uGiCells.x * uGiCells.y, uGiCells.z * 3.0);
  vec2 at = vec2(g.x + 0.5, g.z + 0.5 + band * uGiCells.z);
  return mix(textureLod(atlas, (at + vec2(y0 * uGiCells.x, 0.0)) / size, 0.0),
             textureLod(atlas, (at + vec2(y1 * uGiCells.x, 0.0)) / size, 0.0), fy);
}
vec3 giCoord(vec3 p) {
#ifdef OUTSIDE
  if (outdoors(p)) return clamp((p - uOutMin) * uOutPerMetre, vec3(0.0), uOutCells - 1.0) + vec3(0.0, STREET, 0.0);
#endif
  vec3 g = clamp((p - uGiMin) * uGiPerMetre, vec3(0.0), uGiCells - 1.0);
  // Probes on the two sides of the partition only blend inside its thickness.
  float w = floor((uGiWall.x - uGiMin.x) * uGiPerMetre);
  if (p.z > uGiWall.y && floor(g.x) == w) g.x = w + smoothstep(-0.06, 0.06, p.x - uGiWall.x);
  return g;
}
vec3 giIrradiance(sampler2D atlas, vec3 p, vec3 n) {
#ifdef OUTSIDE
  vec3 g = giCoord(p + n * (outdoors(p) ? 0.5 : 0.22));
#else
  vec3 g = giCoord(p + n * 0.22);
#endif
  return PI * vec3(shIrradiance(giTexel(atlas, g, 0.0), n), shIrradiance(giTexel(atlas, g, 1.0), n), shIrradiance(giTexel(atlas, g, 2.0), n));
}
vec3 giRadiance(sampler2D atlas, vec3 p, vec3 d) {
  vec3 g = giCoord(p);
  vec4 b = vec4(1.0, d);
  return max(vec3(dot(giTexel(atlas, g, 0.0), b), dot(giTexel(atlas, g, 1.0), b), dot(giTexel(atlas, g, 2.0), b)), vec3(0.0));
}
vec4 giDirection(sampler2D atlas, vec3 p) { // dominant direction, share of the light that is directional
  vec3 g = giCoord(p);
  vec4 c = giTexel(atlas, g, 0.0) * 0.21 + giTexel(atlas, g, 1.0) * 0.72 + giTexel(atlas, g, 2.0) * 0.07;
  float l = length(c.yzw);
  return vec4(c.yzw / max(l, 1e-6), saturate(l / max(c.x, 1e-6) / 1.8));
}

vec3 sunCoord(vec3 p) { return (uSunMatrix * vec4(p, 1.0)).xyz; }
float sunGlass(vec3 c) {
  vec3 g = textureLod(uSunGlass, c.xy, 0.0).rgb;
  return (c.z > g.r + 0.0002 ? g.g : 1.0) * g.b;
}
/** The same for the whole disc of the sun: dirt and cracks blur with distance from their pane. */
float sunGlassSoft(vec3 c, vec3 p, float phi) {
  float pane = textureLod(uSunGlass, c.xy, 0.0).r;
  float near = c.z > pane + 0.0002 ? (c.z - pane) * uGlassScale.z : 1e3, front = max(p.x - OUTDOORS, 0.0) / max(-uSunDir.x, 0.1);
  float sum = 0.0;
  for (int i = 0; i < 8; i++) {
    vec2 o = vogel(i, 8, phi) * uGlassScale.xy * SUN_TAN;
    vec3 a = textureLod(uSunGlass, c.xy + o * min(near, front), 0.0).rgb;
    sum += (c.z > a.r + 0.0002 ? a.g : 1.0) * textureLod(uSunGlass, c.xy + o * front, 0.0).b;
  }
  return sum / 8.0;
}
#define CLOTH_WRAP 0.12      // how far past the edge of the light, as a cosine, cloth still catches some
#ifdef OUTSIDE
/** Sun beside the fine map. */
float sunFar(vec3 p) {
  if (!outdoors(p)) return 0.0;
  vec3 c = (uFarMatrix * vec4(p, 1.0)).xyz; vec2 size = vec2(textureSize(uSunFar, 0));
  if (any(lessThan(c.xy, vec2(0.0))) || any(greaterThan(c.xy, vec2(1.0)))) return 1.0;
  vec2 at = c.xy * size - 0.5, f = fract(at); ivec2 b = ivec2(floor(at));
  vec4 lit;
  for (int i = 0; i < 4; i++) lit[i] = step(c.z - 0.008, texelFetch(uSunFar, clamp(b + ivec2(i & 1, i >> 1), ivec2(0), ivec2(size) - 1), 0).r);
  return mix(mix(lit.x, lit.y, f.x), mix(lit.z, lit.w, f.x), f.y);
}
#endif
/** One tap: hard shadow. */
float sunHard(vec3 p) {
  vec3 c = sunCoord(p);
#ifdef OUTSIDE
  if (any(lessThan(c.xy, vec2(0.0))) || any(greaterThan(c.xy, vec2(1.0)))) return sunFar(p);
  if (textureLod(uSunDepth, c.xy, 0.0).r < c.z - 0.0004) return 0.0;
  return outdoors(p) ? 1.0 : sunGlass((uGlassMatrix * vec4(p, 1.0)).xyz);
#endif
  if (any(lessThan(c.xy, vec2(0.0))) || any(greaterThan(c.xy, vec2(1.0)))) return 0.0;
  return textureLod(uSunDepth, c.xy, 0.0).r >= c.z - 0.0004 ? sunGlass(c) : 0.0;
}
#define SKIN_BLUR 0.0023     // half-width in metres of a sharp edge seen in red light that has been through skin
/** Share of the sun's disc in sight, and the half-width in metres of the soft edge there, never less than `blur`. */
vec2 sunSoft(vec3 p, vec3 n, vec2 px, int taps, float blur) {
  // `n` is the face's own normal: across the filter the surface itself recedes along the light by `slope`.
  vec3 nl = vec3(dot(n, uSunRight), dot(n, uSunUp), -dot(n, uSunDir));
  vec2 slope = clamp(-nl.xy / min(nl.z, -0.03), vec2(-14.0), vec2(14.0));
  p += n * 0.0015;
  vec3 c = sunCoord(p);
  if (any(lessThan(c.xy, vec2(-0.01))) || any(greaterThan(c.xy, vec2(1.01)))) {
#ifdef OUTSIDE
    return vec2(sunFar(p + n * 0.1), 0.0);
#else
    return vec2(p.x < OUTDOORS ? 1.0 : 0.0, 0.0);
#endif
  }
  float phi = ign(px, uFrame) * 6.2831853;
  float wide = min(c.z * uSunScale.z, 12.0) * SUN_TAN;
  float sum = 0.0, count = 0.0;
  for (int i = 0; i < 12; i++) {
    vec2 o = vogel(i, 12, phi) * wide;
    float d = textureLod(uSunDepth, c.xy + o * uSunScale.xy, 0.0).r;
    float gap = (c.z - d) * uSunScale.z + min(dot(slope, o), 0.0) - 0.004 - SUN_TEXEL * (abs(slope.x) + abs(slope.y));
    // Only what lies inside the cone of the disc can cover it.
    if (gap > 0.0) { sum += gap; count += 1.0; }
  }
  if (count < 0.5) return vec2(THROUGH_GLASS, 0.0);
  // Covered as far out as the widest edge reaches.
  if (count > 11.5 && sum / 12.0 * SUN_TAN < wide * 0.6) return vec2(0.0);
  float radius = length(vec2(max(sum / count * SUN_TAN, uSunScale.w * 1.1), blur));
  float lit = 0.0;
  // Simplified shapes stray a little from the ones that cast.
  float bias = (0.002 + 0.3 * distance(p, uCam) * 2.0 * uProjInfo.y * uRes.w + SUN_TEXEL * (abs(slope.x) + abs(slope.y))) / uSunScale.z;
  for (int i = 0; i < taps; i++) {
    vec2 o = vogel(i, taps, phi + 2.4) * radius, at = c.xy + o * uSunScale.xy;
    vec2 inside = step(vec2(0.0), at) * step(at, vec2(1.0));
    lit += step(c.z - bias + min(dot(slope, o), 0.0) / uSunScale.z, textureLod(uSunDepth, at, 0.0).r) * inside.x * inside.y;
  }
  return vec2(lit > 0.0 ? lit / float(taps) * THROUGH_GLASS : 0.0, radius);
}
