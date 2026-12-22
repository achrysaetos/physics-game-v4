in vec3 position;
in vec3 normal;
uniform vec3 uPos;
uniform vec4 uQuat;
out vec3 vWorld;
out vec3 vN;
out float vAlong;
void main() {
  vWorld = qrot(uQuat, position) + uPos; vN = qrot(uQuat, normal); vAlong = position.z;
  gl_Position = uViewProj * vec4(vWorld, 1.0);
}
