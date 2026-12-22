/** What the open sky and the far ground show in direction v, exposed. */
vec3 openSky(vec3 v) {
  vec3 low = vec3(1.25, 1.12, 0.95), high = vec3(0.62, 0.78, 1.05);
  return uSkyE * mix(low, high, smoothstep(-0.02, 0.45, v.y)) * (v.y < 0.0 ? 0.35 : 1.0);
}
