// Coated panes of a red dot sight. The front one is a mirror for the lamp's narrow red and clear for the rest, and
// bent so that the lamp stands infinitely far away on the line of the bore: the dot keeps its place on the target
// wherever the eye is.
in vec3 vWorld;
in vec3 vN;
in float vAlong;
layout(location = 0) out vec4 o;    // light, share of the background that is hidden
uniform sampler2D gDepth;
uniform vec4 uQuat;
uniform float uMiddle;
const float DOT = 0.00045;          // half its width in radians, about three minutes of angle across
void main() {
  float zs = texelFetch(gDepth, ivec2(gl_FragCoord.xy), 0).r;
  if (zs < 1.0 && linearDepth(zs) < dot(vWorld - uCam, uCamFwd) - 0.0008) discard;
  vec3 v = normalize(vWorld - uCam), n = normalize(vN), axis = qrot(uQuat, vec3(0.0, 0.0, 1.0));
  float nv = saturate(-dot(v, n)), fresnel = pow(1.0 - nv, 5.0);
  bool front = vAlong > uMiddle;
  // Ruby from the muzzle side, a thin blue-green bloom from the eye's side.
  vec3 coat = front ? (dot(n, axis) > 0.0 ? vec3(0.20, 0.045, 0.022) : vec3(0.05, 0.012, 0.01)) : vec3(0.006, 0.010, 0.012);
  vec3 F = coat + (1.0 - coat) * fresnel, r = reflect(v, n);
  vec3 L = probeRadiance(vWorld, r, 0.04) * F;
  float sun = sunHard(vWorld);
  L += uSunE * sun * (pow(saturate(dot(r, uSunDir)), 3000.0) * 400.0 * F + 0.0035);
  if (front && dot(n, axis) < 0.0) {
    float off = length(cross(v, axis)), pixel = length(fwidth(v)), size = max(DOT, 0.7 * pixel);
    L += vec3(9.0, 0.20, 0.10) * step(0.0, dot(v, axis)) * smoothstep(size + 0.6 * pixel, size - 0.6 * pixel, off);
  }
  o = vec4(eased(L, 1.0, 3.6), saturate(max(F.r, max(F.g, F.b)) + 0.03));
}
