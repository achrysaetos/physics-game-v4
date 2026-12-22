/** What the open sky shows in direction v, exposed, without the pictures of it. `skyAt` in skylight.ts is the same. Below the horizon lies a dim far ground. */
vec3 clearSky(vec3 v) {
  float off = acos(clamp(dot(v, uSunDir), -1.0, 1.0));
  vec3 c = vec3(0.05, 0.16, 0.43) + vec3(1.01, 1.30, 1.15) * exp(-3.0 * max(v.y, 0.0)) + vec3(7.45, 7.14, 4.64) * exp(-6.0 * off) + vec3(0.65, 0.99, 1.74) * exp(-3.0 * off);
  return uSkyE * c * (v.y < 0.0 ? 0.22 : 1.0);
}
/** Light held by a picture as the fourth root of radiance / 12, in units of 11 kilonits. */
vec3 farLight(vec3 coded) { coded *= coded; return coded * coded * 25.4 * uSkyE; }
/** The sky with what stands along its foot, the sun's disc left out. */
vec3 openSky(vec3 v) {
  float lo = uSkylineBand.x, mid = uSkylineBand.y, up = degrees(asin(clamp(v.y, -1.0, 1.0)));
  if (mid <= lo) return clearSky(v);
  float turn = atan(uSunDir.z * v.x - uSunDir.x * v.z, dot(uSunDir.xz, v.xz));
  return farLight(textureLod(uSkyline, vec2(0.5 - turn / (2.0 * PI), up < mid ? mix(1.0, SKY_SPLIT, (max(up, lo) - lo) / (mid - lo)) : SKY_SPLIT * (90.0 - up) / (90.0 - mid)), 0.0).rgb);
}
/** The disc of the sun, far dimmer than it is so that one point does not flood the picture. */
vec3 sunDisc(vec3 v) { return uSunE * 260.0 * smoothstep(0.00545, 0.0042, length(v - uSunDir)); }
