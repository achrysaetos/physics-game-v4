// Dirt and breakage on a pane, shared by the picture and the sun's glass map. q: metres from the pane's centre.
float paneDirt(vec2 q, vec2 half_, float seed, float front) {
  vec2 e = half_ - abs(q);
  float rim = exp(-min(e.x, e.y) * 14.0) + 0.7 * exp(-(q.y + half_.y) * 5.0);
  float cloud = fbm(vec3(q * 2.3, seed * 40.0));
  float grime = 0.10 + 0.34 * smoothstep(0.30, 0.75, cloud) + 0.35 * rim;
  return front > 0.5 ? grime : grime * 0.22;
}
