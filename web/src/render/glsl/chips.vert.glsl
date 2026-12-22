in vec3 position;
in vec4 aPos;    // xyz, radius
in vec4 aLook;   // opacity, kind, heat, seed
out vec3 vWorld;
flat out vec4 vLook;
flat out vec4 vBall;
flat out vec4 vTurn;
flat out vec3 vSun;     // sunlight here, how far the shadow is drawn, share of a pixel it covers
#define SHADOW 7.0
void main() {
  int code = int(aLook.y + 0.5), mat = code >> 4;
  float r = aPos.w * (mat == MAT_GLASS_T || mat == MAT_GLASS_A ? 0.62 : 1.0);
  vec3 to = aPos.xyz - uCam; float far = length(to), px = far * uProjInfo.y * 2.0 * uRes.w, grown = max(r, 0.6 * px);
  vLook = aLook; vBall = vec4(aPos.xyz, grown);
  // It turns as it travels, and lies still when it does.
  vec3 h = hashi(ivec3(int(aLook.w * 65535.0), 11, 5)), axis = normalize(h - 0.5 + vec3(1e-4));
  float a = h.x * 6.2831853 + dot(aPos.xyz, vec3(23.0, 31.0, 19.0));
  vTurn = vec4(axis * sin(a * 0.5), cos(a * 0.5));
  float sun = sunHard(aPos.xyz + uSunDir * r * 1.5);
  vSun = vec3(sun, sun > 0.0 && px < r ? SHADOW * r : 0.0, sq(r / grown));
  vec3 v = to / far, along = -uSunDir + v * dot(uSunDir, v); float l = length(along);
  vec3 x = l > 1e-3 ? along / l : normalize(cross(v, vec3(0.0, 1.0, 0.0))), y = cross(x, v);
  float reach = 1.7 * grown, s = position.x < 0.0 ? -reach : reach + vSun.y * l;
  vWorld = aPos.xyz + x * s + y * position.y * reach;
  gl_Position = unwalled(aPos.xyz) ? vec4(2.0, 2.0, 2.0, 1.0) : uViewProj * vec4(vWorld, 1.0);
}
