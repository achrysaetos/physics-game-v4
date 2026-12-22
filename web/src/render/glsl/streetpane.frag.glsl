// The windows of the street: old glass that shows the houses across the road, a little dust, and the cracks of a shot.
in vec3 vWorld;
in vec2 vAt;
flat in vec3 vN, vU, vV;
flat in vec4 vState;
flat in vec3 vKind;
layout(location = 0) out vec4 o;    // light, share of the background that is hidden
uniform sampler2D gDepth;

/** How bright a crack shines here: rays and rings round the hole in plain glass, small dice all over in tempered. */
float cracks(vec2 q) {
  float w = 0.0007 + length(fwidth(q)) * 0.6;
  if (vKind.y > 0.5) {
    vec2 g = q * 110.0, c = floor(g); float a = 9.0, b = 9.0;
    for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
      vec2 k = c + vec2(x, y); float d = length(k + hash33(vec3(k, vKind.x * 91.0)).xy - g);
      if (d < a) { b = a; a = d; } else b = min(b, d);
    }
    return mix(0.45, 1.0 - smoothstep(0.0, w * 110.0 + 0.04, b - a), smoothstep(0.02, 0.004, w));
  }
  vec2 c = q - vState.yz; float r = length(c), a = atan(c.y, c.x), k = 9.0 + floor(vKind.x * 6.0);
  float ray = abs(fract(a / 6.2831853 * k + 0.35 * vnoise(vec3(r * 9.0, floor(a), vKind.x * 50.0))) - 0.5) / k * 6.2831853 * r;
  float ring = abs(fract(r * 6.0 + 0.8 * vnoise(vec3(a * 2.0, 1.0, vKind.x * 20.0))) - 0.5) / 6.0;
  float s = (1.0 - smoothstep(0.0, w, 0.5 / k * 6.2831853 * r - ray)) + 0.6 * step(r, 0.45) * (1.0 - smoothstep(0.0, w, 0.0833 - ring));
  return max(saturate(s), smoothstep(0.02, 0.012, r));
}
void main() {
  if (unwalled(vWorld)) discard;
  float zs = texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r;
  if (zs < 1.0 && linearDepth(zs) < dot(vWorld - uCam, uCamFwd) - 0.002) discard;
  bool broken = vState.x > 0.5;
  if (broken && length(vAt - vState.yz) < 0.007) discard;
  vec3 v = normalize(vWorld - uCam), n = dot(v, vN) > 0.0 ? -vN : vN;
  // Drawn glass is never flat: each pane bends what it mirrors in its own way.
  vec2 at = vAt * vec2(3.1, 2.3) + vKind.x * 37.0;
  float h = vnoise(vec3(at, 0.5));
  vec2 slope = vec2(vnoise(vec3(at + vec2(0.05, 0.0), 0.5)) - h, vnoise(vec3(at + vec2(0.0, 0.05), 0.5)) - h) * 20.0;
  vec3 m = normalize(n + (vU * (slope.x + 0.5 * (fract(vKind.x * 7.3) - 0.5)) + vV * slope.y) * 0.012 * vKind.z), r = reflect(v, m);
  float nv = max(-dot(v, m), 0.02), F = 0.04 + 0.96 * pow(1.0 - nv, 5.0); F = 2.0 * F / (1.0 + F);
  vec3 near = vWorld + n * 0.3;
  float sun = dot(n, uSunDir) > 0.0 ? sunHard(near) : 0.0;
  vec3 L = probeRadiance(near, r, 0.03) * F + uSunE * sun * pow(saturate(dot(r, uSunDir)), 3000.0) * 400.0 * F;
  // Dust lies thicker low down and in the corners.
  float dirt = 0.03 + 0.05 * fbm(vec3(vAt * 4.0, vKind.x * 13.0)) + 0.05 * smoothstep(0.1, -0.45, vAt.y);
  vec3 light = (uSunE * sun * max(dot(n, uSunDir), 0.0) + giIrradiance(uGi, near, n)) / PI;
  float hide = 1.0 - (1.0 - F) * (1.0 - dirt) * 0.92;
  L = L * (1.0 - dirt) + vec3(0.42, 0.39, 0.34) * light * dirt;
  if (broken) { float c = cracks(vAt); L = mix(L, vec3(0.75, 0.82, 0.8) * light, c); hide = mix(hide, 0.95, c); }
  o = vec4(eased(L, hide, 3.6), hide);
}
