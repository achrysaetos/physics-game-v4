// Powder grains still burning as they fly: short streaks, each a fixed function of the shot's seed and age.
in vec3 position;
uniform sampler2D gDepth;
uniform vec3 uPlumePos, uPlumeDir;
uniform vec4 uPlume;
uniform vec3 uPlumeGlow;
uniform float uSparks;         // how many this shot throws
uniform vec2 uOutSize;
out vec2 vQ;
flat out vec3 vL;
vec3 at(vec3 h, vec3 k, float t) {
  float speed = 30.0 + 120.0 * h.x * h.x, drag = 420.0;
  float a = h.y * 6.2831853, s = 0.10 + 0.34 * k.x * k.x;
  vec3 d = normalize(basisFrom(uPlumeDir) * vec3(cos(a) * s, sin(a) * s, 1.0));
  return uPlumePos + d * speed / drag * (1.0 - exp(-drag * t)) + vec3(0.0, -4.9 * t * t, 0.0);
}
void main() {
  ivec3 id = ivec3(gl_InstanceID, int(uPlume.z * 65535.0), 11);
  vec3 h = hashi(id), k = hashi(id + 5);
  float life = 0.0005 + 0.0022 * k.y * k.y;
  float a = clamp(uPlume.x, 0.0, life), b = clamp(uPlume.y, 0.0, life);
  gl_Position = vec4(2.0, 2.0, 2.0, 1.0); vQ = position.xy; vL = vec3(0.0);
  if (b <= a || float(gl_InstanceID) >= uSparks) return;
  vec4 A = uViewProjNJ * vec4(at(h, k, a), 1.0), B = uViewProjNJ * vec4(at(h, k, b), 1.0);
  vec2 pa = A.xy / A.w * 0.5 * uOutSize, pb = B.xy / B.w * 0.5 * uOutSize;
  vec2 d = pb - pa; float len = length(d); d = len > 0.01 ? d / len : vec2(1, 0);
  float w = 0.9;
  vec2 q = mix(pa, pb, position.x * 0.5 + 0.5) + d * position.x * w + vec2(-d.y, d.x) * position.y * w;
  if (linearDepth(textureLod(gDepth, B.xy / B.w * 0.5 + 0.5, 0.0).r) < B.w - 0.02) return;
  vL = mix(vec3(1.0, 0.36, 0.08), vec3(1.0, 0.62, 0.28), h.z) * uPlumeGlow * 0.02 * (1.0 - 0.6 * b / life) / (1.0 + len * 0.12);
  gl_Position = vec4(q / uOutSize * 2.0, 0.0, 1.0);
}
