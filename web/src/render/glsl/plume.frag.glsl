// The gas itself: a few thousandths of a second of burning powder, marched in a small box in front of the muzzle.
in vec3 vWorld;
layout(location = 0) out vec4 o;
uniform sampler2D gDepth;
uniform vec3 uPlumePos, uPlumeDir;
uniform vec4 uPlume;        // age at the start of the exposure, age at its end, seed, bore radius
uniform vec4 uPlumeShape;   // length m, radius m, fireball share, pressure ratio root
uniform vec3 uPlumeGlow;    // exposed light emitted per metre
uniform vec2 uOutSize;
vec3 emission(vec3 q, float age) {     // q: radial, radial, axial metres from the muzzle
  float seed = uPlume.z, R = uPlume.w, z = q.z, r = length(q.xy);
  float e = age * 1000.0;               // milliseconds
  float push = 1.0 - exp(-e * 5.0);
  vec2 dir = q.xy / max(r, 1e-5);
  float lobes = 0.7 + 0.6 * vnoise(vec3(dir * 1.8, seed * 77.0));
  // Shock bottle: gas leaves faster than sound, over-expands, and is stopped at the Mach disc.
  float disc = 0.67 * 2.0 * R * uPlumeShape.w * exp(-e * 1.1) * push;
  float bottle = R * (1.0 + 4.5 * sin(saturate(z / max(disc, 1e-4)) * 2.2)) * lobes;
  float inside = z < disc ? 1.0 : 0.0;
  float shell = exp(-sq((r - bottle) / (0.22 * bottle + 0.0006))) * inside * 0.55 * exp(-sq(e / 1.4));
  float core = exp(-sq(r / (R * 0.9))) * exp(-z / (R * 3.0)) * exp(-e * 1.6) * 6.0;
  float plate = exp(-sq((z - disc) / (0.10 * disc + 0.001))) * exp(-sq(r / (bottle * 0.55 + 0.001))) * 1.6 * exp(-e * 1.2);
  // Fuel-rich gas meets air behind the disc and burns in rolling lumps that drift off the muzzle.
  float grow = 1.0 - exp(-e * 2.4);
  float reach = uPlumeShape.x * (0.25 + 0.75 * grow), wide = uPlumeShape.y * (0.30 + 0.70 * grow);
  float mid = max(disc * 0.9, reach * (0.40 + 0.30 * smoothstep(0.3, 2.5, e)));
  vec3 n = vec3(q.xy, z - reach * 0.6) / uPlumeShape.y;
  vec3 warp = vec3(vnoise(n * 1.3 + seed * 31.0), vnoise(n * 1.3 + seed * 57.0 + 7.0), vnoise(n * 1.3 + seed * 83.0 + 13.0)) - 0.5;
  float turb = fbm(n * 1.6 + warp * 1.6 + vec3(0.0, 0.0, -e * 0.9) + seed * 131.0);
  float fine = fbm(n * 5.5 + warp * 3.0 + vec3(0.0, 0.0, -e * 1.6) + seed * 17.0);
  vec3 k = vec3(q.xy / wide, (z - mid) / (reach * (z < mid ? 0.42 : 0.60)));
  float d = length(k) + (turb - 0.5) * 1.5 + (fine - 0.5) * 0.45;
  float skin = 1.0 - smoothstep(0.42, 0.95, d);
  float flame = skin * (0.35 + 1.3 * smoothstep(0.35, 0.75, fine)) * uPlumeShape.z * exp(-sq((e - 0.6) / (e < 0.6 ? 0.35 : 1.1))) * smoothstep(0.0, 0.012, z);
  float heat = saturate(core * 0.4 + plate * 0.7 + skin * 0.55 * exp(-e * 0.5));
  vec3 color = mix(vec3(1.0, 0.33, 0.028), vec3(1.0, 0.70, 0.27), heat);
  float open = smoothstep(0.0, 0.03, z);          // the gas is still dark and dense where it leaves the bore
  return color * (core + (shell + plate) * (0.15 + 0.85 * open) + flame * 1.4);
}
void main() {
  vec3 v = normalize(vWorld - uCam);
  mat3 b = basisFrom(uPlumeDir);
  vec3 ro = transpose(b) * (uCam - uPlumePos), rd = transpose(b) * v;
  vec3 half_ = vec3(uPlumeShape.y * 1.5, uPlumeShape.y * 1.5, uPlumeShape.x * 0.52), mid = vec3(0.0, 0.0, uPlumeShape.x * 0.5);
  vec3 inv = 1.0 / rd, A = (mid - half_ - ro) * inv, B = (mid + half_ - ro) * inv, lo = min(A, B), hi = max(A, B);
  float t0 = max(max(lo.x, lo.y), lo.z), t1 = min(min(hi.x, hi.y), hi.z);
  float z = linearDepth(textureLod(gDepth, gl_FragCoord.xy / uOutSize, 0.0).r) / max(dot(v, uCamFwd), 1e-3);
  t1 = min(t1, z);
  if (t1 <= t0) discard;
  const int N = 88;
  float dt = (t1 - t0) / float(N), jitter = ign(gl_FragCoord.xy, uFrame);
  vec3 L = vec3(0.0);
  for (int i = 0; i < N; i++) {
    float when = mix(uPlume.x, uPlume.y, fract(float(i) * 0.61803 + jitter * 0.05));
    if (when >= 0.0) L += emission(ro + rd * (t0 + (float(i) + jitter) * dt), when) * dt;
  }
  // Burning powder smoke hides some of what is behind it.
  o = vec4(L * uPlumeGlow, 0.75 * (1.0 - exp(-luma(L) * 45.0)));
}
