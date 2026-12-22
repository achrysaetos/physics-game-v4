in vec3 vPos;
in vec3 vLocal;
in vec3 vNormal;
in vec4 vClip;
flat in vec4 vExtra;
flat in int vLayer;
flat in vec4 vTurn;
in float vAmount;
layout(location = 0) out vec4 o;
uniform sampler2D gDepth;
void main() {
#ifdef OUTSIDE
  if (unwalled(vPos)) discard;
#endif
  float zs = texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r;
  float here = dot(vPos - uCam, uCamFwd);
  if (zs < 1.0 && linearDepth(zs) < here - 0.0015) discard;
  vec3 v = normalize(vPos - uCam), n = normalize(vNormal);
  float nv = saturate(-dot(v, n)), F = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
  vec3 r = reflect(v, n), t = refract(v, n, 0.66);
  float sun = sunHard(vPos + n * 0.002);
  vec3 glint = uSunE * sun * (pow(saturate(dot(r, uSunDir)), 400.0) * 40.0 * F + pow(saturate(dot(refract(v, n, 0.72), uSunDir)), 30.0) * 0.12);
  vec3 bent = probeRadiance(vPos, t, 0.1);
  vec3 L = probeRadiance(vPos, r, 0.05) * F + bent * vec3(0.62, 0.78, 0.71) * 0.55 + giIrradiance(uGi, vPos, n) / PI * 0.10 + glint;
#ifdef OUTSIDE
  // A flat piece of window is as clear as the window was; only its edges gather light.
  if (outdoors(vPos) && abs(dot(n, qrot(vTurn, vec3(0.0, 0.0, 1.0)))) > 0.9) {
    F = 2.0 * F / (1.0 + F);
    L = probeRadiance(vPos + n * 0.05, r, 0.03) * F + giIrradiance(uGi, vPos, n) / PI * 0.03 + uSunE * sun * pow(saturate(dot(r, uSunDir)), 400.0) * 40.0 * F; o = vec4(eased(L, 0.1 + 0.9 * F, 3.6), 0.1 + 0.9 * F); return;
  }
#endif
  o = vec4(eased(L, 0.55 + 0.4 * F, 3.6), 0.55 + 0.4 * F);
}
