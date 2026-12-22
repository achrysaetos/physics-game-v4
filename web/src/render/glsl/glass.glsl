// The film of dirt on a pane: its colour, and how much of the glass it covers. Painted over the whole shop
// front, and over the glass partition.
uniform sampler2D uFilmFront, uFilmInner;
vec4 paneFilm(vec3 p, float front) {
  return front > 0.5 ? texture(uFilmFront, vec2((3.75 - p.z) / 7.5, (2.95 - p.y) / 2.95)) : texture(uFilmInner, vec2((p.z - 1.70) / 2.06, (2.45 - p.y) / 2.45));
}
#ifdef PANE_LIGHT
uniform samplerCube uFlashDistance;
uniform vec3 uFlashPos, uFlashI;
uniform sampler2D uStreet;          // fourth root of radiance, sun azimuth in the middle
/** The street as seen through the shop front. */
vec3 outside(vec3 v) {
  float turn = atan(uSunDir.z * v.x - uSunDir.x * v.z, dot(uSunDir.xz, v.xz));
  vec3 c = textureLod(uStreet, vec2(0.5 - turn / (2.0 * PI), 0.5 - asin(clamp(v.y, -1.0, 1.0)) / PI), 0.0).rgb;
  c *= c;
  return c * c * 25.4 * uSkyE;
}
vec3 paneAmbient(vec3 p, vec3 n) {
  vec3 a = giIrradiance(uGi, p, n) + giIrradiance(uGi, p, -n) * 0.5;
  if (uFlashOn > 0.0) a += giIrradiance(uFlashGi, p, n);
  return a;
}
/** What dirt on a pane shows, for its share `cover` of the glass. */
vec3 dirtLight(vec3 colour, vec3 p, vec3 v, vec3 ambient, float sun, float front) {
  vec3 lit = colour * (uSunE * sun * (dustPhase(dot(uSunDir, v)) * 1.6 + 0.05) + ambient / PI * 0.7);
  if (front > 0.5) lit += colour * uSkyE * 0.55;
  if (uFlashOn > 0.0) { vec3 d = p - uFlashPos; float r = length(d); lit += uFlashI / max(r * r, 0.01) * 0.08 * step(r, textureLod(uFlashDistance, d, 0.0).r + 0.05); }
  return lit;
}
/** What crushed glass shows: white with a thousand little faces. */
vec3 crushedLight(vec3 v, vec3 ambient, float sun, float front) {
  return uSunE * sun * (dustPhase(dot(uSunDir, v)) * 0.5 + 0.05) + ambient / PI * 0.8 + (front > 0.5 ? uSkyE * 0.4 : vec3(0.0));
}
#endif
