uniform sampler3D uAirGrid, uDrift;   // extinction per metre of what the simulation put into the air; noise
uniform vec3 uAirMin, uAirSize;
uniform float uHaze;           // extinction per metre of the dust that always hangs there
uniform samplerCube uFlashDistance;
uniform vec3 uFlashPos, uFlashI;

float airDensity(vec3 p) {
  float base = uHaze * (0.65 + 0.7 * textureLod(uDrift, (p * vec3(1.1, 1.7, 1.1) + vec3(uTime * 0.05, -uTime * 0.02, 0.0)) / 16.0, 0.0).r);
  return base + textureLod(uAirGrid, (p - uAirMin) / uAirSize, 0.0).r;
}
// Dust throws most light forward and little back: a beam shows against the light and hardly with it.
float dustPhase(float c) {
  float g = 0.72, a = (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5);
  return (mix(1.0, a, 0.75)) / (4.0 * PI);
}
/** Light a speck at p sends to the eye, per unit of scattering: what the room gives it. */
vec3 airGlow(vec3 p) {
  vec3 g = giCoord(p);
  return max(vec3(giTexel(uGi, g, 0.0).x, giTexel(uGi, g, 1.0).x, giTexel(uGi, g, 2.0).x), vec3(0.0));
}
/** What it gets straight from the sun and the flash, seen along v (unit, from eye to p). */
vec3 airBeam(vec3 p, vec3 v) {
  vec3 l = uSunE * sunHard(p) * dustPhase(dot(v, uSunDir));
  if (uFlashOn > 0.0) {
    vec3 d = p - uFlashPos; float r = length(d);
    l += uFlashI / max(r * r, 0.0025) * dustPhase(dot(-d / r, v)) * step(r, textureLod(uFlashDistance, d, 0.0).r + 0.02);
  }
  return l;
}
