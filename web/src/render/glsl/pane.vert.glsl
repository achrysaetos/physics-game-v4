in vec3 position;
in vec3 normal;
in vec3 aPos;
in vec4 aQuat;
in vec3 aSize;
in vec4 aState;   // state, impact u, v, seed
in vec2 aDice;    // mean width of a die, seed
in vec4 aInfo;    // seconds since crazing, 1 in the shop front, 1 tempered, 1 when the west cut applies
out vec3 vWorld;
out vec3 vLocal;
out vec3 vN;
flat out vec3 vNl;
flat out vec3 vHalf;
flat out vec4 vState;
flat out vec4 vInfo;
flat out vec2 vDice;
flat out vec4 vQuat;
#ifdef SUN_MAP
uniform mat4 uShadowViewProj;
#endif
void main() {
  vLocal = position * aSize; vHalf = aSize * 0.5; vState = aState; vInfo = aInfo; vQuat = aQuat; vNl = normal; vDice = aDice;
  vWorld = qrot(aQuat, vLocal) + aPos; vN = qrot(aQuat, normal);
#ifdef SUN_MAP
  gl_Position = uShadowViewProj * vec4(vWorld, 1.0);
#else
  gl_Position = uViewProj * vec4(vWorld, 1.0);
#endif
#ifdef SUN_MAP
  bool gone = aState.x > 1.5;
#else
  bool gone = aState.x > 1.5 && aInfo.y < 0.5;
#endif
  if (gone) gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
}
