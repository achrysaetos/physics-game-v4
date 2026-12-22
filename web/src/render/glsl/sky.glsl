/** What the open sky shows in direction v, exposed. `skyAt` in skylight.ts is the same. Below the horizon lies a dim far ground. */
vec3 openSky(vec3 v) {
  float off = acos(clamp(dot(v, uSunDir), -1.0, 1.0));
  vec3 c = vec3(0.21, 0.30, 0.53) + vec3(0.50, 0.52, 0.56) * exp(-5.0 * max(v.y, 0.0)) + vec3(7.3, 6.4, 5.5) * exp(-4.8 * off) + vec3(0.70, 0.63, 0.56) * exp(-1.6 * off);
  return uSkyE * c * (v.y < 0.0 ? 0.22 : 1.0);
}
#ifdef SKYLINE
uniform sampler2D uSkyline;     // fourth root of radiance / 12, the sun's azimuth in the middle
uniform vec2 uSkylineBand;      // degrees of elevation, the same twice where there is none
vec3 farLight(vec3 coded) { coded *= coded; return coded * coded * 25.4 * uSkyE; }
/** The open sky with the houses and trees of the town along its foot. */
vec3 skyline(vec3 v) {
  float lo = uSkylineBand.x, hi = uSkylineBand.y, up = degrees(asin(clamp(v.y, -1.0, 1.0)));
  if (up > hi || hi <= lo) return openSky(v);
  float turn = atan(uSunDir.z * v.x - uSunDir.x * v.z, dot(uSunDir.xz, v.xz));
  vec3 c = farLight(textureLod(uSkyline, vec2(0.5 - turn / (2.0 * PI), (hi - max(up, lo)) / (hi - lo)), 0.0).rgb);
  return mix(c, openSky(v), smoothstep(hi - 6.0, hi, up));
}
#endif
