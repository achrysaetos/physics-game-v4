uniform sampler3D uAirGrid;
uniform vec3 uAirMin, uAirSize;
uniform float uAirFull;        // extinction per metre at 1.0
uniform float uHaze;           // extinction per metre of the dust that always hangs there
uniform samplerCube uFlashDistance;
uniform vec3 uFlashPos, uFlashI;

float airDensity(vec3 p) {
  float base = uHaze * (0.65 + 0.7 * vnoise(p * vec3(1.1, 1.7, 1.1) + vec3(uTime * 0.05, -uTime * 0.02, 0.0)));
  return base + uAirFull * textureLod(uAirGrid, (p - uAirMin) / uAirSize, 0.0).r;
}
// Dust throws most light forward, some of it everywhere.
float dustPhase(float c) {
  float g = 0.72, a = (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * c, 1.5);
  return (mix(1.0, a, 0.55)) / (4.0 * PI);
}
/** Light a speck at p sends to the eye along v (unit, from eye to p), per unit of scattering. */
vec3 airLight(vec3 p, vec3 v) {
  vec3 l = uSunE * sunHard(p) * dustPhase(dot(v, uSunDir));
  vec3 g = giCoord(p);
  l += max(vec3(giTexel(uGi, g, 0.0).x, giTexel(uGi, g, 1.0).x, giTexel(uGi, g, 2.0).x), vec3(0.0));
  if (uFlashOn > 0.0) {
    vec3 d = p - uFlashPos; float r = length(d);
    l += uFlashI / max(r * r, 0.0025) * dustPhase(dot(-d / r, v)) * step(r, textureLod(uFlashDistance, d, 0.0).r + 0.02);
  }
  return l;
}
