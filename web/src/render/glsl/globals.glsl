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
uniform vec4 uStands;        // up to what height the west, east, north and south wall stand in this picture
uniform vec4 uPillar;        // the column: its middle in x and z, half its width, up to what height it stands
uniform vec4 uStandsIn;      // the partition: its middle in x, half its thickness, the z it starts at, up to what height it stands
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
uniform vec4 uGoneAt[8];     // big loose things that are cut down with all that lies on them: the middle in x and z, which way they run
uniform vec4 uGoneSize[8];   // half their length and width, from what height to what height they are missing
uniform int uGoneN;
uniform int uInHand;         // the thing the player holds: it is never missing
/** Part of a big thing that this picture leaves out, or on it, `below` metres short of how high such things may lie. */
bool cutDown(vec3 p, float below) {
  for (int i = 0; i < uGoneN; i++) {
    vec4 at = uGoneAt[i], size = uGoneSize[i];
    vec2 d = p.xz - at.xy;
    if (p.y > size.z && p.y < size.w - below && abs(at.z * d.x + at.w * d.y) < size.x && abs(at.z * d.y - at.w * d.x) < size.y) return true;
  }
  return false;
}
/** On something that this picture leaves out: stuck to a wall, or part of a big thing or on it. */
bool unwalled(vec3 p) {
  if (cutDown(p, 0.0)) return true;
  vec2 h = 0.5 * uRoom.xz - 0.03;
  return (p.x < -h.x && p.y > uStands.x) || (p.x > h.x && p.y > uStands.y) || (p.z < -h.y && p.y > uStands.z) || (p.z > h.y && p.y > uStands.w)
      || (abs(p.x - uStandsIn.x) < uStandsIn.y + 0.01 && p.z > uStandsIn.z - 0.01 && p.y > uStandsIn.w)
      || (max(abs(p.x - uPillar.x), abs(p.z - uPillar.y)) < uPillar.z + 0.01 && p.y > uPillar.w);
}
