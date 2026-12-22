// Temporal anti-aliasing and upsampling. History alpha counts how many frames it holds.
in vec2 vUv;
layout(location = 0) out vec4 oHistory;
uniform sampler2D uColor, uHistory, gMotion, gDepth;
uniform vec2 uOutSize;
uniform float uStill;       // 1 while neither the world nor the camera moves
uniform float uReset;
uniform float uHistoryScale; // exposure change
vec3 squash(vec3 c) { return c / (1.0 + luma(c)); }
vec3 toYcc(vec3 c) { return vec3(dot(c, vec3(0.25, 0.5, 0.25)), dot(c, vec3(0.5, 0.0, -0.5)), dot(c, vec3(-0.25, 0.5, -0.25))); }
vec3 fromYcc(vec3 c) { float t = c.x - c.z; return vec3(t + c.y, c.x + c.z, t - c.y); }
vec4 catmull(vec2 uv) {
  vec2 p = uv * uOutSize, c = floor(p - 0.5) + 0.5, f = p - c;
  vec2 w0 = f * (-0.5 + f * (1.0 - 0.5 * f)), w1 = 1.0 + f * f * (-2.5 + 1.5 * f), w2 = f * (0.5 + f * (2.0 - 1.5 * f)), w3 = f * f * (-0.5 + 0.5 * f);
  vec2 w12 = w1 + w2, t0 = (c - 1.0) / uOutSize, t12 = (c + w2 / w12) / uOutSize, t3 = (c + 2.0) / uOutSize;
  vec4 s = vec4(0.0); float w = 0.0, k;
  k = w12.x * w0.y;  s += textureLod(uHistory, vec2(t12.x, t0.y), 0.0) * k; w += k;
  k = w0.x * w12.y;  s += textureLod(uHistory, vec2(t0.x, t12.y), 0.0) * k; w += k;
  k = w12.x * w12.y; s += textureLod(uHistory, t12, 0.0) * k; w += k;
  k = w3.x * w12.y;  s += textureLod(uHistory, vec2(t3.x, t12.y), 0.0) * k; w += k;
  k = w12.x * w3.y;  s += textureLod(uHistory, vec2(t12.x, t3.y), 0.0) * k; w += k;
  return max(s / w, vec4(0.0));
}
void main() {
  vec2 at = vUv * uRes.xy;
  ivec2 c = ivec2(floor(at)), hi = ivec2(uRes.xy) - 1;
  vec2 jit = uJitter * 0.5 * uRes.xy;
  vec3 sum = vec3(0.0), all = vec3(0.0), m1 = vec3(0.0), m2 = vec3(0.0); float wsum = 0.0, asum = 0.0, best = 0.0;
  ivec2 nearest = c; float zn = 1.0;
  float sharp = uOutSize.x / uRes.x;       // narrower reconstruction when upsampling
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    ivec2 q = clamp(c + ivec2(x, y), ivec2(0), hi);
    vec3 s = toYcc(squash(max(texelFetch(uColor, q, 0).rgb, vec3(0.0))));
    vec2 d = (vec2(q) + 0.5 - jit - at) * sharp;
    float w = exp(-2.2 * dot(d, d));
    float soft = exp(-0.9 * dot(d, d)); all += s * soft; asum += soft;
    sum += s * w; wsum += w; best = max(best, w);
    m1 += s; m2 += s * s;
    float z = texelFetch(gDepth, q, 0).r;
    if (z < zn) { zn = z; nearest = q; }
  }
  vec3 now = sum / max(wsum, 1e-5);
  m1 /= 9.0; m2 /= 9.0;
  vec3 dev = sqrt(max(m2 - m1 * m1, vec3(0.0)));
  vec2 v = texelFetch(gMotion, nearest, 0).xy;
  if (zn >= 1.0) {
    vec4 far = uPrevViewProjNJ * vec4(worldAt(vUv, 0.9999), 1.0);
    v = vUv - (far.xy / far.w * 0.5 + 0.5);
  }
  vec2 was = vUv - v;
  bool lost = uReset > 0.5 || any(lessThan(was, vec2(0.0))) || any(greaterThan(was, vec2(1.0)));
  vec4 h = uStill > 0.5 ? texelFetch(uHistory, ivec2(gl_FragCoord.xy), 0) : catmull(was);
  if (uHistoryScale != 1.0) h.rgb = squash(unsquash(h.rgb) * uHistoryScale);
  // A first picture has no others to lean on, so it leans on its neighbours.
  if (lost) { oHistory = vec4(fromYcc(all / asum), 1.0); return; }
  float n = h.a;
  vec3 old = toYcc(h.rgb);
  if (uStill > 0.5) {
    // A true running mean: each frame counts by how close its sample fell to this pixel.
    float k = max(best, 0.02);
    n = min(n + k, 256.0);
    oHistory = vec4(fromYcc(mix(old, now, k / n)), n);
    return;
  }
  float px = length(v * uOutSize);
  float wide = mix(1.5, 1.0, saturate(px * 0.5));
  vec3 ext = dev * wide + 0.0008, d = old - m1, q = abs(d / ext);
  float over = max(q.x, max(q.y, q.z));
  if (over > 1.0) { old = m1 + d / over; n = min(n, mix(10.0, 3.0, saturate((over - 1.0) * 0.5))); }
  now = mix(all / asum, now, saturate(n / 5.0));
  n = min(n, mix(16.0, 9.0, saturate(px * 0.25)));
  float a = max(best, 0.15) / (n + 1.0);
  oHistory = vec4(fromYcc(mix(old, now, a)), n + 1.0);
}
