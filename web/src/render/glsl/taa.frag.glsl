// Temporal anti-aliasing and upsampling. History alpha counts the frames it holds, each by how
// close its sample fell to this pixel. The picture beside it is out of
// the filter's range, with the blur circle of a real lens in alpha (output pixels, negative in front).
in vec2 vUv;
layout(location = 0) out vec4 oHistory;
layout(location = 1) out vec4 oPicture;
layout(location = 2) out vec4 oWho;        // which thing was seen here, and how it moved through the room
uniform sampler2D uColor, uHistory, uWho, gMotion, gDepth;
uniform vec2 uOutSize;
uniform float uStill;       // 1 while neither the world nor the camera moves
uniform float uReset;
uniform float uHistoryScale; // exposure change
uniform float uLens, uFocus;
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
// Motion in output pixels, up to 64 either way, finest near rest.
vec2 packMotion(vec2 m) { return sign(m) * sqrt(min(abs(m), 64.0) / 64.0) * 0.5 + 0.5; }
vec2 unpackMotion(vec2 e) { e = e * 2.0 - 1.0; return sign(e) * e * e * 64.0; }
/** Whether the history at this place shows something else: another thing that went another way uncovers what was behind it. */
bool uncovered(vec2 was, float code, vec2 m) {
  ivec2 b = ivec2(floor(was * uOutSize - 0.5)), last = ivec2(uOutSize) - 1;
  for (int i = 0; i < 4; i++) {
    vec4 w = texelFetch(uWho, clamp(b + ivec2(i & 1, i >> 1), ivec2(0), last), 0);
    if (abs(w.x - code) < 0.002 || distance(unpackMotion(w.yz), m) < 0.75 + 0.2 * length(m)) return false;
  }
  return true;
}
/** `d` is the nearest depth around: an edge that carries light of what is in front must not blur like what is behind. */
void keep(vec3 ycc, float n, float d) {
  vec3 c = fromYcc(ycc); oHistory = vec4(c, n);
  oPicture = vec4(unsquash(c), clamp(uLens * (1.0 - uFocus / (d < 1.0 ? linearDepth(d) : uProjInfo.w)), -40.0, 40.0));
}
void main() {
  vec2 at = vUv * uRes.xy;
  ivec2 c = ivec2(floor(at)), hi = ivec2(uRes.xy) - 1;
  vec2 jit = uJitter * 0.5 * uRes.xy;
  vec3 sum = vec3(0.0), all = vec3(0.0), m1 = vec3(0.0), m2 = vec3(0.0), lo = vec3(1e3), top = vec3(-1e3); float wsum = 0.0, asum = 0.0, best = 0.0;
  ivec2 nearest = c; float zn = 1.0;
  float sharp = uOutSize.x / uRes.x, reach = mix(2.2, 1.2, saturate(sharp - 1.0));   // narrower reconstruction when upsampling, but no pixel may go without
  for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
    ivec2 q = clamp(c + ivec2(x, y), ivec2(0), hi);
    vec3 s = toYcc(squash(max(texelFetch(uColor, q, 0).rgb, vec3(0.0))));
    vec2 d = (vec2(q) + 0.5 - jit - at) * sharp;
    float w = exp(-reach * dot(d, d));
    float soft = exp(-0.9 * dot(d, d)); all += s * soft; asum += soft;
    sum += s * w; wsum += w; best = max(best, w);
    m1 += s; m2 += s * s; lo = min(lo, s); top = max(top, s);
    if ((x == 0) != (y == 0)) continue;
    float z = texelFetch(gDepth, q, 0).r;
    if (z < zn) { zn = z; nearest = q; }
  }
  vec3 now = sum / max(wsum, 1e-5);
  m1 /= 9.0; m2 /= 9.0;
  vec3 dev = sqrt(max(m2 - m1 * m1, vec3(0.0)));
  vec2 v = texelFetch(gMotion, nearest, 0).xy;
  // What the camera's own movement does there. A thing at rest has none left, however the camera starts and stops.
  vec2 there = zn < 1.0 ? (vec2(nearest) + 0.5) * uRes.zw : vUv; vec4 far = uPrevViewProjNJ * vec4(worldAt(there, min(zn, 0.9999)), 1.0);
  vec2 cam = there - (zn < 1.0 ? uJitter * 0.5 : vec2(0.0)) - (far.xy / far.w * 0.5 + 0.5);
  if (zn >= 1.0) v = cam;
  vec2 was = vUv - v;
  vec2 id = texelFetch(gMotion, nearest, 0).zw, m = (v - cam) * uOutSize; float code = mod(id.x * 89.0 + id.y * 17.0, 255.0) / 255.0;
  oWho = vec4(code, packMotion(m), 1.0);
  bool lost = uReset > 0.5 || any(lessThan(was, vec2(0.0))) || any(greaterThan(was, vec2(1.0))) || (uStill < 0.5 && uncovered(was, code, m));
  vec4 h = uStill > 0.5 ? texelFetch(uHistory, ivec2(gl_FragCoord.xy), 0) : catmull(was);
  if (uHistoryScale != 1.0) h.rgb = squash(unsquash(h.rgb) * uHistoryScale);
  // A first picture has no others to lean on, so it leans on its neighbours.
  float k = max(best, 0.03);
  if (lost) { keep(all / asum, k, zn); return; }
  float n = h.a;
  vec3 old = toYcc(h.rgb);
  if (uStill > 0.5) {
    // A true running mean.
    n = min(n + k, 256.0);
    keep(mix(old, now, k / n), n, zn);
    return;
  }
  // The fewer pixels are shaded, the less each frame has for this one.
  float px = length(v * uOutSize), full = min(1.0 / sharp, 1.0), moving = saturate(px * 0.5), wide = mix(1.5, 1.0, moving);
  vec3 d = old - m1;
  // Beside a sharp edge at rest, anything seen on either side of it may be right.
  vec3 ext = max(dev * wide, mix(m1 - lo, top - m1, step(0.0, d)) * (1.0 - moving)) + 0.0008, q = abs(d / ext);
  float over = max(q.x, max(q.y, q.z));
  if (over > 1.0) { old = m1 + d / over; n = min(n, mix(10.0, 3.0, saturate((over - 1.0) * 0.5)) * full); }
  now = mix(all / asum, now, saturate(n / (5.0 * full)));
  n = min(n, mix(16.0, 9.0, saturate(px * 0.25)) * full) + k;
  keep(mix(old, now, k / n), n, zn);
}
