layout(location = 0) out vec4 o;
uniform sampler2D uAround, uWas;
uniform float uEase;         // 1 takes the reading as it is
/** Stops to open the lens: a camera reads the light that falls on what fills its picture, the middle above all, and follows it slowly. */
void main() {
  float sum = 0.0, w = 1e-4;
  for (int y = 0; y < 10; y++) for (int x = 0; x < 16; x++) {
    vec2 uv = (vec2(x, y) + 0.5) / vec2(16.0, 10.0), q = uv * 2.0 - 1.0;
    float k = exp(-2.2 * dot(q, q));
    for (int i = 0; i < LEVELS; i++) {
      vec3 s = lightAround(uAround, uv, LOWEST + STOPS * float(i)); float light = s.y / max(s.x, 1e-4);
      float g = k * s.x * smoothstep(-5.0, -4.0, light);     // not the dark beside a cutaway room
      sum += g * (light - (1.0 - SLOPE) * over(light)); w += g;
    }
  }
  float off = sum / w - REST, want = clamp(-off * (off > 0.0 ? 1.1 : 0.25), -1.3, 0.5), was = texelFetch(uWas, ivec2(0), 0).r;
  // A flash is over before a camera can answer it.
  o = vec4(uEase >= 1.0 ? want : was + clamp((want - was) * uEase, -0.03, 0.03), sum / w, 0.0, 1.0);
}
