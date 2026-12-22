in vec3 position;
uniform sampler2D gDepth;
uniform vec2 uOutSize;
uniform float uLens;     // circle of confusion, output px per unit of |1 - focus / z|
uniform float uFocus;
out vec2 vQ;
flat out vec3 vL;
void main() {
  int i = gl_InstanceID;
  vec3 h = hashi(ivec3(i, 7, 1)), k = hashi(ivec3(i, 9, 4));
  float t = uTime;
  vec3 drift = vec3(0.021, -0.0022 - 0.004 * k.x, 0.009) * t;
  vec3 p = h * uAirSize + drift;
  p += 0.16 * vec3(sin(p.z * 2.1 + t * 0.31 + k.x * 2.0), sin(p.x * 1.7 + t * 0.23 + k.y * 2.0), sin(p.x * 1.3 + p.y * 2.0 - t * 0.27 + k.z * 2.0));
  p += 0.012 * sin(t * (0.9 + k.zxy * 1.4) + k * 40.0);
  p = uAirMin + mod(p, uAirSize);
  gl_Position = vec4(2.0, 2.0, 2.0, 1.0); vL = vec3(0.0); vQ = position.xy;
  vec4 c = uViewProjNJ * vec4(p, 1.0);
  if (c.w <= 0.0 || abs(c.x) > c.w || abs(c.y) > c.w) return;
  float z = linearDepth(textureLod(gDepth, c.xy / c.w * 0.5 + 0.5, 0.0).r);
  if (z < c.w) return;
  vec3 v = normalize(p - uCam);
  // Fibres and flakes flash as they turn.
  float twinkle = 0.35 + 1.6 * pow(0.5 + 0.5 * sin(t * (0.6 + 2.5 * k.y) + k.z * 40.0), 6.0);
  float r = mix(0.00006, 0.00020, k.x * k.x * k.x);
  float pxPerM = uOutSize.y / (2.0 * uProjInfo.y * c.w);
  float coc = uLens * abs(1.0 - uFocus / c.w);
  float px = sqrt(sq(2.0 * r * pxPerM) + sq(coc) + sq(1.5));
  vec3 l = uSunE * sunHard(p) * dustPhase(dot(v, uSunDir));
  if (uFlashOn > 0.0) l = airGlow(p) + airBeam(p, v);
  vL = l * twinkle * 2.2 * PI * sq(2.0 * r * pxPerM) / (px * px) * 4.0;
  // One right in front of the lens would be a large faint disc that reads as a stain.
  vL *= 1.0 - smoothstep(0.012, 0.03, px / uOutSize.y);
  if (luma(vL) < 0.0004) return;
  gl_Position = vec4(c.xy + position.xy * px * 1.2 / uOutSize * 2.0 * c.w * 0.5, 0.0, c.w);
}
