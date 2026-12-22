in vec3 aHot;           // exposed intensity
uniform float uFine;    // 1 draws only what is thinner than a pixel or so, 0 only the rest
flat out vec3 vLight;
void main() {
  float thin, per = splat(thin);
  vLight = aHot * per;
  if ((thin < 0.8) != (uFine > 0.5)) gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
}
