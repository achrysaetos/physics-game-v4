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
  // Light from the open side: next to a wall the point straight above may lie inside it.
  vec3 free = aPos.xyz - v * 0.2;
  vec3 g = giCoord(free), all = PI * max(vec3(giTexel(uGi, g, 0.0).x, giTexel(uGi, g, 1.0).x, giTexel(uGi, g, 2.0).x), vec3(0.0));
  vSky = max(all, giIrradiance(uGi, free, vec3(0, 1, 0)) * 0.35 + giIrradiance(uGi, free, -v) * 0.65) * 1.15;
  if (uFlashOn > 0.0) vSky += giIrradiance(uFlashGi, aPos.xyz, -v);
  gl_Position = unwalled(aPos.xyz) ? vec4(2.0, 2.0, 2.0, 1.0) : uViewProj * vec4(vWorld, 1.0);
}
