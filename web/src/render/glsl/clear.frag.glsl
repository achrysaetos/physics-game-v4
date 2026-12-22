// Things that only shine: the cornea and the tear line. Drawn over the finished surface below them.
in vec3 vPos;
in vec3 vNormal;
layout(location = 0) out vec4 o;    // light, share of the background that is hidden
uniform sampler2D gDepth, uAo;
uniform samplerCube uFlashDistance;
uniform vec3 uFlashPos, uFlashI;
float shine(vec3 n, vec3 v, vec3 l, float a2) {
  vec3 h = normalize(l + v);
  return D_GGX(a2, saturate(dot(n, h))) * V_Smith(a2, max(dot(n, v), 0.05), saturate(dot(n, l))) * (0.025 + 0.975 * pow(1.0 - saturate(dot(v, h)), 5.0)) * saturate(dot(n, l));
}
void main() {
  float zs = texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r;
  if (linearDepth(zs) < linearDepth(gl_FragCoord.z) - 0.0006) discard;
  vec3 v = normalize(uCam - vPos), n = normalize(vNormal);
  n = faceforward(n, -v, n);
  float F = 0.025 + 0.975 * pow(1.0 - saturate(dot(n, v)), 5.0);
  // Lids and lashes keep most of the room out of an eye.
  float open = mix(0.35, 1.0, textureLod(uAo, gl_FragCoord.xy * uRes.zw, 0.0).r);
  vec3 L = probeRadiance(vPos, reflect(-v, n), 0.06) * F * open;
  L += uSunE * shine(n, v, uSunDir, 0.00002) * sunSoft(vPos, n, gl_FragCoord.xy, 6, 0.0).x;
  if (uFlashOn > 0.0) {
    vec3 d = uFlashPos - vPos; float r = length(d);
    L += uFlashI / max(r * r, 0.01) * shine(n, v, d / r, 0.0003) * step(r, textureLod(uFlashDistance, -d, 0.0).r + 0.02);
  }
  o = vec4(eased(L, 1.0, 3.6), F);
}
