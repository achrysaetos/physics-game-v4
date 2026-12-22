in vec3 position;          // x: which corner
in vec3 aPos;
in vec4 aQuat;
in vec4 aFirst, aLast;     // corners in metres from the middle, two a vector
in vec4 aState;            // state, impact u, v, seconds since
in vec3 aKind;             // seed, 1 where the glass is tempered, how wavy it is
out vec3 vWorld;
out vec2 vAt;
flat out vec3 vN, vU, vV;
flat out vec4 vState;
flat out vec3 vKind;
void main() {
  int i = int(position.x + 0.5);
  vAt = i == 0 ? aFirst.xy : i == 1 ? aFirst.zw : i == 2 ? aLast.xy : aLast.zw;
  vU = qrot(aQuat, vec3(1.0, 0.0, 0.0)); vV = qrot(aQuat, vec3(0.0, 1.0, 0.0)); vN = cross(vU, vV);
  vWorld = aPos + vU * vAt.x + vV * vAt.y; vState = aState; vKind = aKind;
  gl_Position = aState.x > 1.5 ? vec4(2.0, 2.0, 2.0, 1.0) : uViewProj * vec4(vWorld, 1.0);
}
