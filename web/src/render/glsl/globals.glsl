uniform mat4 uViewProj;      // jittered
uniform mat4 uInvViewProj;   // jittered
uniform mat4 uViewProjNJ;
uniform mat4 uPrevViewProjNJ;
uniform mat4 uView;
uniform vec4 uRes;           // internal width, height, 1/width, 1/height
uniform vec4 uProjInfo;      // tan(fovY/2)*aspect, tan(fovY/2), near, far
uniform vec3 uCam;
uniform vec3 uCamFwd;
uniform vec3 uRoom;          // inside width, height, depth
uniform vec2 uJitter;        // clip-space offset
uniform float uTime;
uniform float uExposure;
uniform int uFrame;
uniform ivec4 uEffort;       // steps through the air, occlusion slices, taps in the sun's edge, taps in the lens blur

float linearDepth(float d) { return uProjInfo.z * uProjInfo.w / (uProjInfo.w - d * (uProjInfo.w - uProjInfo.z)); }
vec3 worldAt(vec2 uv, float d) {
  vec4 p = uInvViewProj * vec4(uv * 2.0 - 1.0, d * 2.0 - 1.0, 1.0);
  return p.xyz / p.w;
}
