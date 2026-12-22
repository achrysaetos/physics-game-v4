in vec3 vWorld;
in vec3 vLocal;
in vec3 vN;
flat in vec3 vNl;
flat in vec3 vHalf;
flat in vec4 vState;
flat in vec4 vInfo;
flat in vec4 vQuat;
layout(location = 0) out vec4 o;
void main() {
  if (abs(vNl.z) < 0.5) discard;
  // What the glass and its film of dirt take away.
  float t = (vInfo.y > 0.5 ? 0.785 : 0.843) * (1.0 - paneFilm(vWorld, vInfo.y).a);
  if (vState.x > 0.5) t *= mix(1.0, vInfo.z > 0.5 ? 0.45 : 0.8, step(length(vLocal.xy - vState.yz), vInfo.x * 1500.0));
  o = vInfo.y > 0.5 ? vec4(1.0, 1.0, t, 1.0) : vec4(gl_FragCoord.z, t, 1.0, 1.0);
}
