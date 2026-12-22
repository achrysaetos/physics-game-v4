in vec4 aLook;          // material or -1 for smoke; how much of the same cloud lies toward the sun, along the whole way to it, and overhead
flat out vec4 vLight;   // what it sends to the eye, optical depth through the middle
void main() {
  float thin, per = splat(thin);
  vLight = vec4(0.0);
  if (per <= 0.0) return;
  vec3 p = aAt.xyz, v = normalize(p - uCam), wide = sqrt(max(aVar, vec3(0.0)));
  float sun = 0.0;
  for (int i = 0; i < 4; i++) sun += sunHard(p + wide * (vec3(i & 1, i >> 1, (i & 1) ^ (i >> 1)) * 2.0 - 1.0));
  // Smoke of a cartridge: grains a third of a micrometre wide, a quarter of what they stop is soaked up, and blue is stopped more than red.
  // In thick dust the light goes on from grain to grain and comes out on all sides.
  float many = aLook.z / (aLook.z + 1.5);
  vec3 tint = vec3(0.66, 0.72, 0.79);
  if (aLook.x >= 0.0) {
    // A heap has the colour of light that met many grains, one grain alone is much paler (Kubelka and Munk), the more so
    // as most of the light only bends a little round it.
    vec3 heap = powder(int(aLook.x + 0.5)), lost = sq2((1.0 - heap) / (1.0 + heap));
    tint = mix((1.0 - lost) / (1.0 - 0.55 * lost), heap, many);
  }
  vec3 l = uSunE * sun * 0.25 * (dustPhase(dot(v, uSunDir)) * exp(-aLook.y) + 0.17 * many * exp(-0.35 * aLook.y));
  l += airGlow(p) * (0.35 + 0.65 * exp(-0.7 * aLook.w));
  if (uFlashOn > 0.0) {
    vec3 d = p - uFlashPos; float r = length(d);
    l += giRadiance(uFlashGi, p, vec3(0.0)) + uFlashI / max(r * r, 0.0025) * dustPhase(dot(-d / max(r, 1e-4), v)) * step(r, textureLod(uFlashDistance, d, 0.0).r + 0.02);
  }
  vLight = vec4(tint * l, aAt.w * per);
}
