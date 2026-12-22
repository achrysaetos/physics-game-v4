#define PI 3.14159265359
#define saturate(x) clamp(x, 0.0, 1.0)

float sq(float x) { return x * x; }
vec3 sq2(vec3 x) { return x * x; }
float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }
/** How much light a stored colour throws back, the shine every surface has included. The empty sky gets a middle value. */
float paper(vec3 root) { float a = luma(root * root); return a < 1e-4 ? 0.5 : a + 0.04; }
vec3 qrot(vec4 q, vec3 v) { return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v); }

// Hashes: Jarzynski and Olano, "Hash Functions for GPU Rendering", pcg family.
uvec3 pcg3d(uvec3 v) {
  v = v * 1664525u + 1013904223u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  v ^= v >> 16u;
  v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
  return v;
}
vec3 hash33(vec3 p) { return vec3(pcg3d(uvec3(ivec3(floor(p))))) * (1.0 / 4294967295.0); }
vec3 hashi(ivec3 p) { return vec3(pcg3d(uvec3(p))) * (1.0 / 4294967295.0); }
float hash13(vec3 p) { return hash33(p).x; }

float vnoise(vec3 p) {
  vec3 i = floor(p), f = p - i;
  f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  float a = mix(mix(mix(hash13(i), hash13(i + vec3(1,0,0)), f.x),
                    mix(hash13(i + vec3(0,1,0)), hash13(i + vec3(1,1,0)), f.x), f.y),
                mix(mix(hash13(i + vec3(0,0,1)), hash13(i + vec3(1,0,1)), f.x),
                    mix(hash13(i + vec3(0,1,1)), hash13(i + vec3(1,1,1)), f.x), f.y), f.z);
  return a;
}
/** A turn onto no axis in particular, so that a flat face never cuts a noise along its grid. */
const mat3 ASKEW = mat3(0.0, 0.80, 0.60, -0.80, 0.36, -0.48, -0.60, -0.48, 0.64);
float fbm(vec3 p) {
  float s = 0.0, a = 0.5;
  for (int i = 0; i < 4; i++) { s += a * vnoise(p); p = p * 2.03 + 17.1; a *= 0.5; }
  return s / 0.9375;
}

float ign(vec2 px, int frame) {
  px += 5.588238 * float(frame & 63);
  return fract(52.9829189 * fract(dot(px, vec2(0.06711056, 0.00583715))));
}
vec2 vogel(int i, int n, float phi) {
  float r = sqrt((float(i) + 0.5) / float(n)), a = float(i) * 2.39996323 + phi;
  return r * vec2(cos(a), sin(a));
}

/** Some corners of a model have no direction. One such pixel, not a number, would blacken all that the filters mix it into. */
vec3 unit(vec3 n, vec3 other) { float l = dot(n, n); return l > 1e-12 ? n * inversesqrt(l) : other; }
vec2 octEncode(vec3 n) {
  n /= abs(n.x) + abs(n.y) + abs(n.z);
  return n.z >= 0.0 ? n.xy : (1.0 - abs(n.yx)) * vec2(n.x >= 0.0 ? 1.0 : -1.0, n.y >= 0.0 ? 1.0 : -1.0);
}
vec3 octDecode(vec2 e) {
  vec3 n = vec3(e, 1.0 - abs(e.x) - abs(e.y));
  float t = max(-n.z, 0.0);
  n.xy += vec2(n.x >= 0.0 ? -t : t, n.y >= 0.0 ? -t : t);
  return normalize(n);
}

mat3 basisFrom(vec3 n) {
  float s = n.z >= 0.0 ? 1.0 : -1.0, a = -1.0 / (s + n.z), b = n.x * n.y * a;
  return mat3(vec3(1.0 + s * n.x * n.x * a, s * b, -s * n.x), vec3(b, s + n.y * n.y * a, -n.y), n);
}

// SH, L1, coefficients of radiance; irradiance reconstruction after Geomerics (non-negative).
float shIrradiance(vec4 c, vec3 n) {
  float r0 = max(c.x, 1e-6);
  vec3 r1 = c.yzw / 3.0;     // the mean of radiance times direction
  float l1 = length(r1);
  if (l1 < 1e-7) return r0;
  float q = 0.5 * (1.0 + dot(r1 / l1, n));
  float k = min(l1 / r0, 0.95);
  float p = 1.0 + 2.0 * k, a = (1.0 - k) / (1.0 + k);
  return r0 * (a + (1.0 - a) * (p + 1.0) * pow(max(q, 0.0), p));
}

// Rows of spec/materials.json.
#define MAT_CONCRETE 0
#define MAT_BRICK 1
#define MAT_PLASTER 2
#define MAT_DRYWALL 3
#define MAT_PINE 4
#define MAT_PLY 5
#define MAT_STEEL 6
#define MAT_ALU 7
#define MAT_TILE 8
#define MAT_GLASS_T 9
#define MAT_GLASS_A 10
#define MAT_BRASS 11
#define MAT_LEAD 12
#define MAT_COPPER 13
#define MAT_POLYMER 14
#define MAT_RUBBER 15
#define MAT_CARD 16
#define MAT_CLOTH 17
#define MAT_SKIN 18
#define MAT_SOLE 19
#define MAT_LEATHER 20
#define MAT_WOOL 21
#define MAT_KEVLAR 22
#define MAT_SHELL 23
// What else a wall is made of inside: `BASE_COAT`, `ADHESIVE` and `CEMENT` of the failure crate.
#define LOOK_BASE 24
#define LOOK_ADHESIVE 25
#define LOOK_CEMENT 26

// Surface classes in the G-buffer.
#define CLASS_STD 0
#define CLASS_SKIN 1
#define CLASS_HAIR 2
#define CLASS_CLOTH 3
#define CLASS_EYE 4
#define CLASS_COAT 5
#define CLASS_ANISO 6
#define CLASS_CUT 7     // face that only a cutaway shows

// BRDF
float D_GGX(float a2, float nh) { float d = (nh * a2 - nh) * nh + 1.0; return a2 / (PI * d * d + 1e-9); }
float V_Smith(float a2, float nv, float nl) {
  return 0.5 / (nl * sqrt((nv - nv * a2) * nv + a2) + nv * sqrt((nl - nl * a2) * nl + a2) + 1e-6);
}
float D_Aniso(float at, float ab, float th, float bh, float nh) {
  float a2 = at * ab; vec3 d = vec3(ab * th, at * bh, a2 * nh); float s = dot(d, d);
  return a2 * a2 * a2 / (PI * s * s + 1e-12);
}
vec3 F_Schlick(vec3 f0, float vh) { return f0 + (vec3(saturate(50.0 * f0.g)) - f0) * pow(1.0 - vh, 5.0); }
float burley(float nv, float nl, float vh, float r) {
  float f90 = 0.5 + 2.0 * vh * vh * r;
  return (1.0 + (f90 - 1.0) * pow(1.0 - nl, 5.0)) * (1.0 + (f90 - 1.0) * pow(1.0 - nv, 5.0)) / PI * mix(1.0, 1.0 / 1.51, r);
}
// Karis' fit of the split-sum BRDF table.
vec2 envBrdf(float rough, float nv) {
  vec4 r = rough * vec4(-1.0, -0.0275, -0.572, 0.022) + vec4(1.0, 0.0425, 1.04, -0.04);
  float a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
  return vec2(-1.04, 1.04) * a004 + r.zw;
}
vec3 aoMultiBounce(float v, vec3 albedo) {
  vec3 a = 2.0404 * albedo - 0.3324, b = -4.7951 * albedo + 0.6417, c = 2.7552 * albedo + 0.6903;
  return max(vec3(v), ((v * a + b) * v + c) * v);
}
/** What shows through blood this many metres thick: it lets a little red through and next to nothing else, and dries brown. */
vec3 under(vec3 albedo, float thick, float dry) {
  vec3 through = exp(-vec3(6000.0, 34000.0, 38000.0) * thick);
  return albedo * through + mix(vec3(0.022, 0.0016, 0.0013), vec3(0.030, 0.0085, 0.0045), dry) * (1.0 - through);
}
