in vec3 position;
in vec4 aPos;    // xyz, radius
in vec4 aLook;   // opacity, kind, heat, seed
out vec2 vQ;
out vec3 vWorld;
flat out vec4 vLook;
flat out vec4 vBall;
flat out vec3 vSky;
void main() {
  vQ = position.xy * 1.15; vLook = aLook; vBall = aPos;
  vec3 v = normalize(aPos.xyz - uCam), x = normalize(cross(v, vec3(0, 1, 0))), y = cross(x, v);
  vWorld = aPos.xyz + (x * vQ.x + y * vQ.y) * aPos.w;
  vSky = giIrradiance(uGi, aPos.xyz, vec3(0, 1, 0)) * 0.5 + giIrradiance(uGi, aPos.xyz, -v) * 0.5;
  if (uFlashOn > 0.0) vSky += giIrradiance(uFlashGi, aPos.xyz, -v);
  gl_Position = uViewProj * vec4(vWorld, 1.0);
}
