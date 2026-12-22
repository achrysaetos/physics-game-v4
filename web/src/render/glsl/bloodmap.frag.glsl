in vec3 vRest; in vec3 vN; flat in float vBone;
layout(location = 0) out vec4 oPos; layout(location = 1) out vec4 oNormal;
uniform float uSkin;
void main() { oPos = vec4(vRest, vBone + 1.0); oNormal = vec4(normalize(vN), uSkin); }
