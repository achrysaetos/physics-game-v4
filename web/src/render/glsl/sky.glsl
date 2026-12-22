/** What the open sky shows in direction v, exposed. `skyAt` in skylight.ts is the same. Below the horizon lies a dim far ground. */
vec3 openSky(vec3 v) {
  float off = acos(clamp(dot(v, uSunDir), -1.0, 1.0));
  vec3 c = vec3(0.21, 0.30, 0.53) + vec3(0.50, 0.52, 0.56) * exp(-5.0 * max(v.y, 0.0)) + vec3(7.3, 6.4, 5.5) * exp(-4.8 * off) + vec3(0.70, 0.63, 0.56) * exp(-1.6 * off);
  return uSkyE * c * (v.y < 0.0 ? 0.22 : 1.0);
}
